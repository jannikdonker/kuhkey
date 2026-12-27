import { test, expect } from "../fixtures";
import {
  createVault,
  CRYPTO,
  expectUnlocked,
  goBack,
  lockVault,
  openCreateVault,
  PASSWORD,
  pickVault,
  unlockVault,
} from "../helpers";

test("create vault form checks the name and the passwords", async ({ app: page, vault, step }) => {
  const name = page.getByPlaceholder("e.g. Work");
  const password = page.getByPlaceholder("Enter master password");
  const repeat = page.getByPlaceholder("Repeat master password");
  const createBtn = page.getByRole("button", { name: "Create vault" });

  await step("a vault needs a name and a password", async () => {
    await openCreateVault(page);
    await expect(createBtn).toBeDisabled();
    await name.fill(vault);
    await expect(createBtn).toBeDisabled();
  });

  await step("see how strong the password is", async () => {
    await password.fill("moo");
    await expect(page.getByText("Weak", { exact: true })).toBeVisible();
    await password.fill("purple cows jump over 7 lazy fences");
    await expect(page.getByText("Very strong", { exact: true })).toBeVisible();
  });

  await step("both passwords have to match", async () => {
    await repeat.fill("something else");
    await expect(page.getByText("Passwords don't match")).toBeVisible();
    await expect(createBtn).toBeDisabled();
    await repeat.fill("purple cows jump over 7 lazy fences");
    await expect(page.getByText("Passwords match")).toBeVisible();
    await expect(createBtn).toBeEnabled();
  });

  await step("show the passwords, only one at a time", async () => {
    await expect(password).toHaveAttribute("type", "password");
    await page.getByRole("button", { name: "Show" }).first().click();
    await expect(password).toHaveAttribute("type", "text");
    await expect(repeat).toHaveAttribute("type", "password");
    // the first one says "Hide" now, so only the second "Show" is left
    await page.getByRole("button", { name: "Show" }).click();
    await expect(password).toHaveAttribute("type", "password");
    await expect(repeat).toHaveAttribute("type", "text");
  });

  await step("go back without making the vault", async () => {
    await goBack(page);
    await expect(page.getByText("Welcome back")).toBeVisible();
    await page.getByRole("button", { name: "Select vault" }).click();
    await expect(page.getByRole("button", { name: "Create new vault" })).toBeVisible();
    await expect(page.getByRole("button", { name: vault, exact: true })).toHaveCount(0);
  });
});

test("create a vault, unlock and lock it", async ({ app: page, vault, step }) => {
  const password = page.getByPlaceholder("Enter master password");
  const unlockBtn = page.getByRole("button", { name: "Unlock" });

  await step("make a new vault", async () => {
    await createVault(page, vault);
  });

  await step("the wrong password doesnt open it", async () => {
    await pickVault(page, vault);
    await password.fill("wrong password");
    await unlockBtn.click();
    // the button is off while it tries the password
    await expect(unlockBtn).toBeDisabled(CRYPTO);
    await expect(unlockBtn).toBeEnabled(CRYPTO);
    await expect(page.getByText("Welcome back")).toBeVisible();
  });

  await step("show and hide the password", async () => {
    await password.fill(PASSWORD);
    await page.getByRole("button", { name: "Show" }).click();
    await expect(password).toHaveAttribute("type", "text");
    await page.getByRole("button", { name: "Hide" }).click();
    await expect(password).toHaveAttribute("type", "password");
  });

  await step("the right password opens it", async () => {
    await unlockBtn.click();
    await expectUnlocked(page, vault);
    await expect(page.getByText("All entries · 0", { exact: true })).toBeVisible();
    await expect(page.getByText("Your vault is empty")).toBeVisible();
  });

  await step("lock it and unlock it again", async () => {
    await lockVault(page);
    await unlockVault(page, vault);
  });
});
