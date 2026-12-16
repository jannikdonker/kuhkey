import { test, expect } from "../fixtures";

test("create vault, unlock, add entry with generated stuff", async ({ app: page, step }) => {
  await step("make a new vault", async () => {
    // vault picker is a custom dropdown (#204), open it and pick "Create new vault"
    await page.getByRole("button", { name: "Select vault" }).click();
    await page.getByRole("button", { name: "Create new vault" }).click();
    await expect(page.getByText("Create a new vault")).toBeVisible();

    const createBtn = page.getByRole("button", { name: "Create vault" });
    await expect(createBtn).toBeDisabled();

    await page.getByPlaceholder("e.g. Work").fill("Test vault");
    await page.getByPlaceholder("Enter master password").fill("moo-moo-123");
    await page.getByPlaceholder("Repeat master password").fill("moo-moo-123");
    await expect(page.getByText("Passwords match")).toBeVisible();
    await createBtn.click();
  });

  await step("unlock it with the master password", async () => {
    // TODO: pick "Test vault" once vaults come from kuhkey_core
    await expect(page.getByText("Welcome back")).toBeVisible();
    await page.getByRole("button", { name: "Select vault" }).click();
    await page.getByRole("button", { name: "personal", exact: true }).click();
    await page.getByPlaceholder("Enter master password").fill("moo-moo-123");
    await page.getByRole("button", { name: "Unlock" }).click();
    await expect(page.getByText("All entries · 15")).toBeVisible();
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
    await expect(page.getByText("All entries · 16")).toBeVisible();
    await expect(page.getByRole("heading", { name: "Cow Shop" })).toBeVisible();
    // list and detail both show it, last one is the detail
    await expect(page.getByText(genUser, { exact: true }).last()).toBeVisible();

    await page.getByRole("button", { name: "show", exact: true }).click();
    await expect(page.getByText(genPhrase, { exact: true })).toBeVisible();
  });
});
