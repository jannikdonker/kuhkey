import type { Page } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { test, expect } from "../fixtures";

// vaults are real files now and stay on disk, so every run needs its own name
const VAULT = `Test vault ${Date.now()}`;
const PASSWORD = "moo-moo-123";

// argon2 is slow in debug builds: ~4s on ci, and unlocking runs it twice. default 5s is too short
const CRYPTO = { timeout: 30_000 };

async function unlock(page: Page) {
  await page.getByRole("button", { name: "Select vault" }).click();
  await page.getByRole("button", { name: VAULT, exact: true }).click();
  await page.getByPlaceholder("Enter master password").fill(PASSWORD);
  await page.getByRole("button", { name: "Unlock" }).click();
  // only the header of an open vault has a lock button
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toBeVisible(CRYPTO);
  await expect(page.getByRole("button", { name: VAULT, exact: true })).toBeVisible();
}

// the app saves into the real data dir, windows doesnt let us move it with an env var.
// the vault name is plain text in the file, so this only deletes the vault from this run
test.afterEach(() => {
  const dir = path.join(process.env.APPDATA!, "de.kuhkey");
  if (!fs.existsSync(dir)) return;
  for (const file of fs.readdirSync(dir)) {
    const vault = path.join(dir, file);
    if (file.endsWith(".barn") && fs.readFileSync(vault).includes(VAULT)) {
      fs.rmSync(vault);
    }
  }
});

test("create vault, unlock, add entry, lock and unlock again", async ({ app: page, step }) => {
  await step("make a new vault", async () => {
    // vault picker is a custom dropdown (#204), open it and pick "Create new vault"
    await page.getByRole("button", { name: "Select vault" }).click();
    await page.getByRole("button", { name: "Create new vault" }).click();
    await expect(page.getByText("Create a new vault")).toBeVisible();

    const createBtn = page.getByRole("button", { name: "Create vault" });
    await expect(createBtn).toBeDisabled();

    await page.getByPlaceholder("e.g. Work").fill(VAULT);
    await page.getByPlaceholder("Enter master password").fill(PASSWORD);
    await page.getByPlaceholder("Repeat master password").fill(PASSWORD);
    await expect(page.getByText("Passwords match")).toBeVisible();
    await createBtn.click();
    // back on the login once the vault is encrypted and saved
    await expect(page.getByText("Welcome back")).toBeVisible(CRYPTO);
  });

  await step("unlock it with the master password", async () => {
    await unlock(page);
    await expect(page.getByText("All entries · 0", { exact: true })).toBeVisible();
    await expect(page.getByText("Your vault is empty")).toBeVisible();
  });

  await step("add a new login", async () => {
    await page.getByRole("button", { name: "New entry" }).click();
    await page.getByPlaceholder("Name", { exact: true }).fill("Cow Shop");
    await page.getByPlaceholder("URL", { exact: true }).fill("cowshop.example.com");
  });

  // the row around each field, both rows have a Generate + Settings button
  const username = page.getByPlaceholder("Username", { exact: true });
  const password = page.getByPlaceholder("Password", { exact: true });
  const userRow = page.locator("div.relative").filter({ has: username });
  const pwRow = page.locator("div.relative").filter({ has: password });

  let genUser = "";
  await step("let kuhkey make up a username", async () => {
    // default ends with 4 numbers
    await userRow.getByRole("button", { name: "Generate" }).click();
    await expect(username).toHaveValue(/\d{4}$/);
    genUser = await username.inputValue();
  });

  let genPw = "";
  await step("generate a random password", async () => {
    // default is 20 long
    await pwRow.getByRole("button", { name: "Generate" }).click();
    await expect(password).not.toHaveValue("");
    genPw = await password.inputValue();
    expect(genPw).toHaveLength(20);
  });

  await step("switch the generator to passphrase", async () => {
    await pwRow.getByRole("button", { name: "Settings" }).click();
    await page.getByRole("button", { name: "Passphrase", exact: true }).click();
    await expect(page.getByText("Separator")).toBeVisible();
    // back button is only an icon, so its the first button
    await page.getByRole("button").first().click();
  });

  let genPhrase = "";
  await step("generate a passphrase instead", async () => {
    await pwRow.getByRole("button", { name: "Generate" }).click();
    // psw can have a "-" too, so first wait till it changed
    await expect(password).not.toHaveValue(genPw);
    genPhrase = await password.inputValue();
    // default is 3 words with "-"
    expect(genPhrase.split("-")).toHaveLength(3);
  });

  await step("save and check the new login", async () => {
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByText("All entries · 1", { exact: true })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Cow Shop" })).toBeVisible();
    // list and detail both show it, last one is the detail
    await expect(page.getByText(genUser, { exact: true }).last()).toBeVisible();

    await page.getByRole("button", { name: "show", exact: true }).click();
    await expect(page.getByText(genPhrase, { exact: true })).toBeVisible();
  });

  await step("lock it, unlock again, the login is still there", async () => {
    await page.getByRole("button", { name: "Lock", exact: true }).click();
    await expect(page.getByText("Welcome back")).toBeVisible();

    // read from disk again, so this only works if the entry was really saved
    await unlock(page);
    await expect(page.getByText("All entries · 1", { exact: true })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Cow Shop" })).toBeVisible();
    await page.getByRole("button", { name: "show", exact: true }).click();
    await expect(page.getByText(genPhrase, { exact: true })).toBeVisible();
  });
});
