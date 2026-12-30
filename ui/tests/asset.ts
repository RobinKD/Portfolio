import { screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";

/** The page of an asset, in front of the section it was opened from. */
export function assetPage(): HTMLElement {
  const page = document.querySelector<HTMLElement>(".asset-page");
  if (!page) throw new Error("no page of an asset");
  return page;
}

export async function openFigures(): Promise<HTMLElement> {
  const page = within(assetPage());
  await userEvent.click(
    await page.findByText(/^(See all the figures|Voir tous les chiffres)/),
  );
  return assetPage();
}

/** What changes the asset itself, from any section that lists it. */
export async function openSettings(name?: string | RegExp): Promise<void> {
  const click = async (name: string | RegExp) => {
    await userEvent.click(await screen.findByRole("button", { name }));
  };
  if (name) await click(name);
  await click("Asset settings");
}
