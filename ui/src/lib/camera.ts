/**
 * Reads a QR code with the camera of the phone. Each picture stays in the memory of the page, is
 * replaced by the next one, and is never sent or saved.
 */
import { decodeQR } from "qr/decode.js";

import { FormError } from "./errors";

/** Enough for a code that takes a fifth of the picture. */
const SIDE = 640;
/** Between two pictures, in ms, so that the page stays quick. */
const PAUSE = 100;
/** For the application to come back to the front after Android asked for the permission, in ms. */
const RETURN = 1000;

interface Handlers {
  /** Gets the text of a code. Returns whether to stop there. */
  onread: (text: string) => boolean;
  /** The camera stopped by itself: with an error, or `null` when the application left the front. */
  onstop: (error: FormError | null) => void;
}

/** Only the Android application has a camera to offer: elsewhere the web engine refuses it. */
export const canScan = (): boolean =>
  window.systemBars !== undefined && "mediaDevices" in navigator;

/**
 * Shows the camera in `video` and reads codes in the square at its centre. Android asks for the
 * permission at that moment. Returns what stops the camera, which can be called at any time.
 */
export function scan(
  video: HTMLVideoElement,
  { onread, onstop }: Handlers,
): () => void {
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d", { willReadFrequently: true });
  let stream: MediaStream | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let ended = false;

  function end() {
    ended = true;
    clearTimeout(timer);
    document.removeEventListener("visibilitychange", leaveIfHidden);
    stream?.getTracks().forEach((track) => {
      track.stop();
    });
    video.srcObject = null;
    // Forgets the last picture.
    canvas.width = 0;
  }

  function stop(error: FormError | null) {
    if (ended) return;
    end();
    onstop(error);
  }

  function leaveIfHidden() {
    if (document.hidden) stop(null);
  }

  function look() {
    const text = context && read(video, canvas, context);
    if (text !== null && onread(text)) end();
    if (!ended) timer = setTimeout(look, PAUSE);
  }

  async function start() {
    const opened = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: {
        facingMode: "environment",
        width: { ideal: 1280 },
        height: { ideal: 720 },
      },
    });
    stream = opened;
    if (ended) {
      // Closed while Android was asking.
      end();
      return;
    }
    // Another application can take the camera.
    opened.getVideoTracks()[0]?.addEventListener("ended", () => {
      stop(new FormError("camera_failed"));
    });
    // Not before: the question of Android itself hides the page.
    document.addEventListener("visibilitychange", leaveIfHidden);
    if (document.hidden) setTimeout(leaveIfHidden, RETURN);
    video.srcObject = opened;
    await video.play();
    look();
  }

  start().catch((error: unknown) => {
    stop(new FormError(reason(error)));
  });
  return end;
}

/** The text of the code in front of the camera, if there is one. */
function read(
  video: HTMLVideoElement,
  canvas: HTMLCanvasElement,
  context: CanvasRenderingContext2D,
): string | null {
  const { videoWidth: width, videoHeight: height } = video;
  const side = Math.min(width, height);
  if (side === 0) return null;
  canvas.width = canvas.height = SIDE;
  const [x, y] = [(width - side) / 2, (height - side) / 2];
  context.drawImage(video, x, y, side, side, 0, 0, SIDE, SIDE);
  try {
    return decodeQR(context.getImageData(0, 0, SIDE, SIDE));
  } catch {
    // Most pictures hold no code, or one that is not sharp.
    return null;
  }
}

function reason(error: unknown) {
  const name = error instanceof DOMException ? error.name : "";
  if (name === "NotAllowedError") return "camera_refused";
  return name === "NotFoundError" ? "camera_missing" : "camera_failed";
}
