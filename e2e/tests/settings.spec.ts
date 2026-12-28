import { test, expect } from "../fixtures";
import { createVault, goBack, unlockVault } from "../helpers";

//TODO: test the other settings too once they do something, for now only the theme works
test("switch the theme", async ({ app: page, vault, step }) => {
  // the theme is set on <html>, without it the app follows the system
  const html = page.locator("html");
  const button = (name: string) => page.getByRole("button", { name, exact: true });

  await step("open the settings", async () => {
    await createVault(page, vault);
    await unlockVault(page, vault);
    await button("Settings").click();
    await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
    await expect(html).not.toHaveAttribute("data-theme");
  });

  await step("dark", async () => {
    await button("Dark").click();
    await expect(html).toHaveAttribute("data-theme", "dark");
  });

  await step("light", async () => {
    await button("Light").click();
    await expect(html).toHaveAttribute("data-theme", "light");
  });

  await step("it stays when you leave the settings", async () => {
    await goBack(page);
    await expect(page.getByText("Your vault is empty")).toBeVisible();
    await expect(html).toHaveAttribute("data-theme", "light");
  });

  await step("auto follows the system again", async () => {
    await button("Settings").click();
    await button("Auto").click();
    await expect(html).not.toHaveAttribute("data-theme");
  });
});
