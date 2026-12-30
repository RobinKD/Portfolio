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
