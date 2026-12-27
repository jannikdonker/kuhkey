import { test, expect } from "../fixtures";
import { createVault, fillLogin, goBack, unlockVault } from "../helpers";

test("generate passwords, passphrases and usernames", async ({ app: page, vault, step }) => {
  const result = page.getByPlaceholder('Press "Generate"');
  const generateBtn = page.getByRole("button", { name: "Generate", exact: true });
  const mode = (name: string) => page.getByRole("button", { name, exact: true });
  const field = (name: string) => page.getByLabel(name, { exact: true });

  await step("open the generator from the header", async () => {
    await createVault(page, vault);
    await unlockVault(page, vault);
    await page.getByRole("button", { name: "Generator", exact: true }).click();
    await expect(result).toHaveValue("");
  });

  await step("generate a password", async () => {
    // default is 20 long
    await generateBtn.click();
    await expect(result).toHaveValue(/^.{20}$/);
  });

  await step("a longer password without lookalikes", async () => {
    await field("Length").fill("64");
    await field("Exclude lookalikes").check();
    await generateBtn.click();
    await expect(result).toHaveValue(/^[^0Oo1Il]{64}$/);
  });

  await step("a password with only numbers", async () => {
    await field("A-Z").uncheck();
    await field("a-z").uncheck();
    await field("!&@%#").uncheck();
    await generateBtn.click();
    await expect(result).toHaveValue(/^[2-9]{64}$/);
  });

  await step("nothing to pick from shows an error", async () => {
    await field("0-9").uncheck();
    await generateBtn.click();
    await expect(page.getByText("charset is empty")).toBeVisible();
  });

  await step("generate a passphrase", async () => {
    // default is 3 words with "-"
    await mode("Passphrase").click();
    await generateBtn.click();
    await expect(result).toHaveValue(/^[A-Z][a-z]+(-[A-Z][a-z]+){2}$/);
    await expect(page.getByText("charset is empty")).toHaveCount(0);
  });

  await step("change the words, case and separator", async () => {
    await field("Words").fill("5");
    await page.getByRole("combobox").selectOption("upper");
    await field("Separator").fill(".");
    await generateBtn.click();
    await expect(result).toHaveValue(/^[A-Z]+(\.[A-Z]+){4}$/);
  });

  await step("generate a username", async () => {
    // default is 2 words and 4 numbers
    await mode("Username").click();
    await generateBtn.click();
    await expect(result).toHaveValue(/^([A-Z][a-z]+){2}\d{4}$/);
  });

  await step("numbers in front and a separator", async () => {
    await field("Numbers in front").check();
    await field('Separator "_"').check();
    await generateBtn.click();
    await expect(result).toHaveValue(/^\d{4}[A-Z][a-z]+_[A-Z][a-z]+$/);
  });

  await step("the settings are still there when you come back", async () => {
    await goBack(page);
    await expect(page.getByText("Your vault is empty")).toBeVisible();
    // the empty vault has its own button for the generator
    await page.getByRole("button", { name: "Generate password" }).click();
    await expect(field("Numbers in front")).toBeChecked();
    await mode("Passphrase").click();
    await expect(field("Words")).toHaveValue("5");
  });
});

test("generate a username and password for a new login", async ({ app: page, vault, step }) => {
  // the row around each field, both rows have a Generate + Settings button
  const username = page.getByPlaceholder("Username", { exact: true });
  const password = page.getByPlaceholder("Password", { exact: true });
  const userRow = page.locator("div.relative").filter({ has: username });
  const pwRow = page.locator("div.relative").filter({ has: password });

  await step("start a new login", async () => {
    await createVault(page, vault);
    await unlockVault(page, vault);
    await page.getByRole("button", { name: "New entry" }).click();
    await fillLogin(page, { name: "Cow Shop" });
  });

  await step("let kuhkey make up a username", async () => {
    await userRow.getByRole("button", { name: "Generate" }).click();
    await expect(username).toHaveValue(/^([A-Z][a-z]+){2}\d{4}$/);
  });

  let genUser = "";
  await step("a username without numbers", async () => {
    await userRow.getByRole("button", { name: "Settings" }).click();
    await page.getByLabel("Numbers", { exact: true }).uncheck();
    await goBack(page);
    await userRow.getByRole("button", { name: "Generate" }).click();
    await expect(username).toHaveValue(/^([A-Z][a-z]+){2}$/);
    genUser = await username.inputValue();
  });

  await step("generate a random password", async () => {
    // default is 20 long
    await pwRow.getByRole("button", { name: "Generate" }).click();
    await expect(password).toHaveValue(/^.{20}$/);
  });

  let genPhrase = "";
  await step("switch to a passphrase instead", async () => {
    await pwRow.getByRole("button", { name: "Settings" }).click();
    await page.getByRole("button", { name: "Passphrase", exact: true }).click();
    await page.getByLabel("Words", { exact: true }).fill("4");
    await goBack(page);
    await pwRow.getByRole("button", { name: "Generate" }).click();
    await expect(password).toHaveValue(/^[A-Z][a-z]+(-[A-Z][a-z]+){3}$/);
    genPhrase = await password.inputValue();
  });

  await step("save it and check the new login", async () => {
    // still there after the trips to the settings
    await expect(page.getByPlaceholder("Name", { exact: true })).toHaveValue("Cow Shop");
    await page.getByRole("button", { name: "Save", exact: true }).click();

    const details = page.getByRole("main");
    await expect(details.getByRole("heading", { name: "Cow Shop" })).toBeVisible();
    await expect(details.getByText(genUser, { exact: true })).toBeVisible();
    await details.getByRole("button", { name: "show", exact: true }).click();
    await expect(details.getByText(genPhrase, { exact: true })).toBeVisible();
  });
});
