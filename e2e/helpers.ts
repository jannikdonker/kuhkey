import { expect, type Page } from "@playwright/test";

export const PASSWORD = "moo-moo-123";

// argon2 is slow in debug builds: ~4s on ci, and unlocking runs it twice. default 5s is too short
export const CRYPTO = { timeout: 30_000 };

export type Login = {
  name?: string;
  url?: string;
  username?: string;
  password?: string;
  notes?: string;
};

// back button is only an icon without a name, but its always the first button
export async function goBack(page: Page) {
  await page.getByRole("button").first().click();
}

// vault picker is a custom dropdown (#204), open it and pick "Create new vault"
export async function openCreateVault(page: Page) {
  await page.getByRole("button", { name: "Select vault" }).click();
  await page.getByRole("button", { name: "Create new vault" }).click();
  await expect(page.getByText("Create a new vault")).toBeVisible();
}

export async function createVault(page: Page, vault: string) {
  await openCreateVault(page);
  await page.getByPlaceholder("e.g. Work").fill(vault);
  await page.getByPlaceholder("Enter master password").fill(PASSWORD);
  await page.getByPlaceholder("Repeat master password").fill(PASSWORD);
  await page.getByRole("button", { name: "Create vault" }).click();
  // back on the login once the vault is encrypted and saved
  await expect(page.getByText("Welcome back")).toBeVisible(CRYPTO);
}

export async function pickVault(page: Page, vault: string) {
  await page.getByRole("button", { name: "Select vault" }).click();
  // not exact, the entry count is also in the button
  await page.getByRole("button", { name: vault }).click();
}

export async function unlockVault(page: Page, vault: string) {
  await pickVault(page, vault);
  await page.getByPlaceholder("Enter master password").fill(PASSWORD);
  await page.getByRole("button", { name: "Unlock" }).click();
  await expectUnlocked(page, vault);
}

export async function expectUnlocked(page: Page, vault: string) {
  // only the header of an open vault has a lock button
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toBeVisible(CRYPTO);
  await expect(page.getByRole("button", { name: vault, exact: true })).toBeVisible();
}

export async function lockVault(page: Page) {
  await page.getByRole("button", { name: "Lock", exact: true }).click();
  await expect(page.getByText("Welcome back")).toBeVisible();
}

// only fills the fields you give it
export async function fillLogin(page: Page, login: Login) {
  const fields = {
    Name: login.name,
    URL: login.url,
    Username: login.username,
    Password: login.password,
    Notes: login.notes,
  };
  for (const [placeholder, value] of Object.entries(fields)) {
    if (value !== undefined) {
      await page.getByPlaceholder(placeholder, { exact: true }).fill(value);
    }
  }
}

export async function addLogin(page: Page, login: Login) {
  await page.getByRole("button", { name: "New entry" }).click();
  await fillLogin(page, login);
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("button", { name: "New entry" })).toBeVisible();
}

// all logins in the list on the left, without the "New entry" button
export function loginRows(page: Page) {
  return page.locator("aside").getByRole("button").filter({ hasNotText: "New entry" });
}

// one login in the list on the left
export function loginRow(page: Page, name: string) {
  return loginRows(page).filter({ hasText: name });
}
