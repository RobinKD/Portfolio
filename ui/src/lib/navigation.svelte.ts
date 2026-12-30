import { tick } from "svelte";

import type { Section } from "./sections";

let show: (section: Section) => void = () => undefined;

/** The application tells how to show a section. */
export function followSections(how: (section: Section) => void): void {
  show = how;
}

/** What another section was asked to start once it is shown. */
export const asked = $state({ import: false });

/** Leaves the current section for another one, from anywhere in it. */
export function showSection(section: Section): void {
  show(section);
}

/** The asset whose page is shown. The section waits behind it, as it was. */
let opened = $state<string | null>(null);
/** Where the user was in that section. */
let origin: { position: number; opener: Element | null } | null = null;

export const openedAsset = () => opened;

export async function openAsset(id: string): Promise<void> {
  origin = { position: scrollY, opener: document.activeElement };
  opened = id;
  await tick();
  scrollTo(0, 0);
}

/** Goes back to where the user was. */
export async function closeAsset(): Promise<void> {
  const { position = 0, opener = null } = origin ?? {};
  leaveAsset();
  await tick();
  scrollTo(0, position);
  if (opener instanceof HTMLElement && opener.isConnected)
    opener.focus({ preventScroll: true });
  else focusSection();
}

/** Keeps the keyboard in the section when what it was on is gone. */
export function focusSection(): void {
  const title = document.querySelector<HTMLElement>("main h1");
  if (!title) return;
  title.tabIndex = -1;
  title.focus({ preventScroll: true });
}

/** For another section, which starts at its top. */
export function leaveAsset(): void {
  opened = null;
  origin = null;
}
