/**
 * Android's back button goes back in the history of the page, and closes the application at its
 * start. So whatever it should close first, such as a dialog, gets an entry in the history.
 */
/** What closes a layer returns `false` if the layer stays open for now. */
type Close = () => unknown;

// The way back closes what is open: the page itself must not move.
history.scrollRestoration = "manual";

const layers: Close[] = [];
let scheduled = false;
/** Whether the history is on its way to the entry `match` asked for. */
let moving = false;

/** The state of each entry is the number of layers open at that point. */
const depth = () => (typeof history.state === "number" ? history.state : 0);

window.addEventListener("popstate", () => {
  if (moving) {
    moving = false;
    match();
    return;
  }
  while (layers.length > depth()) {
    const close = layers.pop();
    if (close?.() === false) {
      layers.push(close);
      schedule();
      return;
    }
  }
});

/** Adds or removes entries until there is one for each layer. */
function match() {
  if (moving) return;
  while (depth() < layers.length) history.pushState(depth() + 1, "");
  if (depth() > layers.length) {
    moving = true;
    history.go(layers.length - depth());
  }
}

/** Waits for a layer that opens in place of another, because removing an entry takes time. */
function schedule() {
  if (scheduled) return;
  scheduled = true;
  queueMicrotask(() => {
    scheduled = false;
    match();
  });
}

/** Calls `close` on the next way back, and again if it returns `false`. Returns what to call once the layer is closed. */
export function onBack(close: Close): () => void {
  layers.push(close);
  schedule();
  return () => {
    const index = layers.lastIndexOf(close);
    if (index < 0) return;
    layers.splice(index, 1);
    schedule();
  };
}
