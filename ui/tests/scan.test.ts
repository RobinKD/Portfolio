import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { decodeQR } from "qr/decode.js";
import { beforeEach, describe, expect, it, vi } from "vitest";

import PairDialog from "../src/components/PairDialog.svelte";
import type { AppError } from "../src/lib/errors";
import { settings } from "../src/lib/settings.svelte";
import { sync } from "../src/lib/sync.svelte";
import drawn from "../../crates/sync/tests/fixtures/qr.txt?raw";

/** What `crates/sync` puts in a code and how it draws it, as its own test checks. */
const [TEXT = "", SIZE = "", PATH = ""] = drawn.split("\n");
const QR = { size: Number(SIZE), path: PATH };

interface View {
  /** Of the whole code in a square picture of 480 pixels. */
  width: number;
  /** In degrees. */
  turned?: number;
  /** Times each pixel is mixed with its neighbours. */
  blur?: number;
}

/** A picture of the drawn code on a grey table, as a camera sees it. */
function photo(path: string, size: number, view: View) {
  const { width, turned = 0, blur = 0 } = view;
  const side = 480;
  const dark = new Set(
    path.match(/M\d+ \d+(?=h1v1h-1z)/g)?.map((square) => square.slice(1)),
  );
  const angle = (turned * Math.PI) / 180;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const shade = (x: number, y: number) => {
    const u = Math.floor(((cos * x + sin * y) / width + 0.5) * size);
    const v = Math.floor(((cos * y - sin * x) / width + 0.5) * size);
    if (Math.min(u, v) < 0 || Math.max(u, v) >= size) return 120;
    return dark.has(`${String(u)} ${String(v)}`) ? 45 : 215;
  };
  const middle = (side - 1) / 2;
  let grey: number[] = Array.from({ length: side * side }, (_, i) =>
    shade((i % side) - middle, Math.floor(i / side) - middle),
  );
  for (let round = 0; round < blur; round += 1) {
    const from = grey;
    const at = (i: number) => from[i] ?? 120;
    const mean = (i: number) => (at(i - 1) + at(i) + at(i + 1)) / 3;
    grey = from.map((_, i) => (mean(i - side) + mean(i) + mean(i + side)) / 3);
  }
  const data = new Uint8ClampedArray(side * side * 4).fill(255);
  grey.forEach((value, i) => data.fill(value, i * 4, i * 4 + 3));
  return { width: side, height: side, data };
}

const PAIRED = {
  devices: [{ id: "a", name: "PC", synchronised: null }],
  paired: "a",
};

const NOTHING = photo("", 1, { width: 0 });

const sizes = [120, 200, 300, 440];
const views: View[] = [
  ...sizes.map((width) => ({ width })),
  ...sizes.map((width) => ({ width, turned: 7, blur: 1 })),
  ...sizes.map((width) => ({ width, turned: -20 })),
  { width: 300, turned: 90, blur: 2 },
  { width: 300, turned: 180, blur: 3 },
  { width: 220, turned: 45, blur: 1 },
];

let calls: [string, unknown][];
/** What the camera sees. */
let picture: ReturnType<typeof photo>;
/** Answers the page once the user has answered Android. */
let answer: { allow: () => void; refuse: (name: string) => void };
const camera = {
  stop: vi.fn(),
  ended: (): void => undefined,
  addEventListener: (_: string, listener: () => void) =>
    (camera.ended = listener),
};
const getUserMedia = vi.fn();
let refusal: AppError | null;
const onclose = vi.fn();

function hide(hidden: boolean) {
  vi.spyOn(document, "hidden", "get").mockReturnValue(hidden);
  document.dispatchEvent(new Event("visibilitychange"));
}

function open({ android = true } = {}) {
  if (android) vi.stubGlobal("systemBars", { show: vi.fn() });
  sync.state = {
    devices: [],
    unreachable: null,
    pairing: {
      codes: [{ address: "192.168.1.20", written: "AAAA-1111" }],
      qr: QR,
      error: null,
      isOtherVersion: false,
    },
    paired: null,
    activity: null,
    last: null,
  };
  render(PairDialog, { onclose });
}

const click = (name: string) =>
  userEvent.click(screen.getByRole("button", { name }));
const SCAN = "Scan the code of the other device";
const scanner = () => screen.queryByRole("dialog", { name: SCAN });
const entered = () =>
  calls.filter(([command]) => command === "enter_pairing_code");

/** Opens the camera and waits for its pictures. */
async function openCamera() {
  open();
  await click(SCAN);
  answer.allow();
  await waitFor(() => {
    expect(screen.getByLabelText("Picture of the camera")).toHaveProperty(
      "srcObject",
      expect.anything(),
    );
  });
}

beforeEach(() => {
  calls = [];
  refusal = null;
  picture = NOTHING;
  settings.language = "en";
  mockIPC((command, args) => {
    calls.push([command, args]);
    // As a command fails.
    // eslint-disable-next-line @typescript-eslint/only-throw-error
    if (command === "enter_pairing_code" && refusal) throw refusal;
    return null;
  });
  vi.restoreAllMocks();
  onclose.mockReset();
  camera.stop.mockReset();
  camera.ended = () => undefined;
  getUserMedia.mockReset().mockReturnValue(
    new Promise((resolve, reject) => {
      const stream = {
        getTracks: () => [camera],
        getVideoTracks: () => [camera],
      };
      answer = {
        allow: () => {
          resolve(stream);
        },
        refuse: (name) => {
          reject(new DOMException("", name));
        },
      };
    }),
  );
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia },
  });
  // jsdom has neither pictures nor videos.
  const { prototype } = HTMLVideoElement;
  vi.spyOn(prototype, "videoWidth", "get").mockReturnValue(1280);
  vi.spyOn(prototype, "videoHeight", "get").mockReturnValue(720);
  vi.spyOn(prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    drawImage: vi.fn(),
    getImageData: () => picture,
  } as unknown as CanvasRenderingContext2D & GPUCanvasContext);
});

describe("the QR code of this device", () => {
  it.each(views)("is read by a camera: $width, $turned, $blur", (view) => {
    open();
    const image = screen.getByRole("img", { name: /QR code of this device/ });
    const size = Number(image.getAttribute("viewBox")?.split(" ")[2]);
    const path = image.querySelector("path")?.getAttribute("d") ?? "";
    expect(decodeQR(photo(path, size, view))).toBe(TEXT);
  });
});

describe("scanning", () => {
  it("is offered on Android only", () => {
    open({ android: false });
    expect(screen.getByText("AAAA-1111")).toBeTruthy();
    expect(screen.queryByRole("button", { name: SCAN })).toBeNull();
  });

  it("asks for the camera on request only, then enters what it read", async () => {
    await openCamera();
    expect(getUserMedia).toHaveBeenCalledOnce();
    expect(getUserMedia.mock.calls[0]?.[0]).toMatchObject({ audio: false });
    picture = photo(QR.path, QR.size, { width: 300 });
    await waitFor(() => {
      expect(entered()).toEqual([["enter_pairing_code", { code: TEXT }]]);
    });
    expect(scanner()).toBeNull();
    expect(camera.stop).toHaveBeenCalled();
    expect(onclose).not.toHaveBeenCalled();
  });

  it("keeps the focus in the dialog while it connects and once paired", async () => {
    await openCamera();
    picture = photo(QR.path, QR.size, { width: 300 });
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: "Cancel" }),
      );
    });
    // Not the button that starts the synchronisation: the name is to be checked first.
    if (sync.state) sync.state = { ...sync.state, ...PAIRED };
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: "Later" }),
      );
    });
  });

  it("stops when the other device pairs first", async () => {
    await openCamera();
    if (sync.state) sync.state = { ...sync.state, ...PAIRED };
    await waitFor(() => {
      expect(scanner()).toBeNull();
    });
    expect(camera.stop).toHaveBeenCalled();
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Later" }),
    );
  });

  it("does not ask before the button is used", () => {
    open();
    expect(getUserMedia).not.toHaveBeenCalled();
  });

  it("explains why a code of this application was refused", async () => {
    refusal = { code: "code_refused" };
    await openCamera();
    picture = photo(QR.path, QR.size, { width: 300 });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("may have expired");
  });

  it("goes on after a code that is not ours", async () => {
    await openCamera();
    // Any other code, whose text the interface does not show.
    const { encodeQR } = await import("qr");
    const rows = encodeQR("https://example.com", "raw", { border: 4 });
    const squares = rows.flatMap((row, y) =>
      row.map((dark, x) => (dark ? `M${String(x)} ${String(y)}h1v1h-1z` : "")),
    );
    picture = photo(squares.join(""), rows.length, { width: 300 });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("does not come from this application");
    expect(alert.textContent).not.toContain("example");
    expect(entered()).toEqual([]);
    expect(camera.stop).not.toHaveBeenCalled();
    picture = photo(QR.path, QR.size, { width: 300 });
    await waitFor(() => {
      expect(entered()).toHaveLength(1);
    });
  });

  it.each([
    ["NotAllowedError", "The camera is not allowed"],
    ["NotFoundError", "No camera was found"],
    ["NotReadableError", "The camera does not answer"],
  ])("leads back to the written code after %s", async (name, text) => {
    open();
    await click(SCAN);
    answer.refuse(name);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(text);
    expect(alert.textContent).toContain("ype the written code");
    expect(scanner()).toBeNull();
    // The next attempt does not start with the old message.
    await userEvent.type(screen.getByLabelText(/^Or the written code/), "A");
    await click("Pair");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("stops the camera with its dialog, but keeps the pairing open", async () => {
    await openCamera();
    const dialog = screen.getByRole("dialog", { name: SCAN });
    await userEvent.click(within(dialog).getByRole("button"));
    expect(camera.stop).toHaveBeenCalled();
    expect(scanner()).toBeNull();
    expect(onclose).not.toHaveBeenCalled();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("stops the camera on the way back", async () => {
    await openCamera();
    await waitFor(() => {
      expect(history.state).toBe(2);
    });
    history.back();
    await waitFor(() => {
      expect(scanner()).toBeNull();
    });
    expect(camera.stop).toHaveBeenCalled();
    expect(onclose).not.toHaveBeenCalled();
  });

  it("never starts a camera allowed after the dialog was closed", async () => {
    open();
    await click(SCAN);
    const dialog = screen.getByRole("dialog", { name: SCAN });
    await userEvent.click(within(dialog).getByRole("button"));
    answer.allow();
    await waitFor(() => {
      expect(camera.stop).toHaveBeenCalled();
    });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("stops the camera in the background, but not while Android asks", async () => {
    open();
    await click(SCAN);
    hide(true);
    answer.allow();
    await waitFor(() => {
      expect(screen.getByLabelText("Picture of the camera")).toHaveProperty(
        "srcObject",
        expect.anything(),
      );
    });
    hide(false);
    expect(camera.stop).not.toHaveBeenCalled();
    hide(true);
    expect(camera.stop).toHaveBeenCalled();
    await waitFor(() => {
      expect(scanner()).toBeNull();
    });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says so when the camera is taken away", async () => {
    await openCamera();
    camera.ended();
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("another application uses it");
    expect(scanner()).toBeNull();
  });
});
