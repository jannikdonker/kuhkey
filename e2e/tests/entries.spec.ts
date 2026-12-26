import { test, expect } from "../fixtures";
import {
  addLogin,
  createVault,
  fillLogin,
  lockVault,
  loginRow,
  loginRows,
  unlockVault,
} from "../helpers";

const COW_SHOP = {
  name: "Cow Shop",
  url: "cowshop.example.com",
  username: "bella",
  password: "gr4ss-is-gr33n",
  notes: "buy more hay",
};

test("add a login and find it again after locking", async ({ app: page, vault, step }) => {
  const details = page.getByRole("main");
  const saveBtn = page.getByRole("button", { name: "Save", exact: true });

  await step("open a new vault", async () => {
    await createVault(page, vault);
    await unlockVault(page, vault);
  });

  await step("a login needs a name", async () => {
    await page.getByRole("button", { name: "Add first login" }).click();
    await saveBtn.click();
    await expect(page.getByText("entry name is missing")).toBeVisible();
    // goes away as soon as you type
    await fillLogin(page, { name: "Moo" });
    await expect(page.getByText("entry name is missing")).toHaveCount(0);
  });

  await step("cancel doesnt save it", async () => {
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect(page.getByText("All entries · 0", { exact: true })).toBeVisible();
  });

  await step("add a login", async () => {
    await addLogin(page, COW_SHOP);
    await expect(page.getByText("All entries · 1", { exact: true })).toBeVisible();
    await expect(loginRow(page, COW_SHOP.name)).toContainText(COW_SHOP.username);
    await expect(details.getByRole("heading", { name: COW_SHOP.name })).toBeVisible();
    await expect(details.getByRole("heading", { name: COW_SHOP.url })).toBeVisible();
    await expect(details.getByText(COW_SHOP.username, { exact: true })).toBeVisible();
    await expect(details.getByText(COW_SHOP.notes)).toBeVisible();
  });

  await step("the password is hidden until you show it", async () => {
    const password = details.getByText(COW_SHOP.password, { exact: true });
    await expect(password).toHaveCount(0);
    await details.getByRole("button", { name: "show", exact: true }).click();
    await expect(password).toBeVisible();
    await details.getByRole("button", { name: "hide", exact: true }).click();
    await expect(password).toHaveCount(0);
  });

  await step("lock it, unlock again, the login is still there", async () => {
    await lockVault(page);
    // read from disk again, so this only works if the login was really saved
    await unlockVault(page, vault);
    await expect(page.getByText("All entries · 1", { exact: true })).toBeVisible();
    await expect(details.getByRole("heading", { name: COW_SHOP.name })).toBeVisible();
    await details.getByRole("button", { name: "show", exact: true }).click();
    await expect(details.getByText(COW_SHOP.password, { exact: true })).toBeVisible();
  });
});

test("edit a login and ask before deleting it", async ({ app: page, vault, step }) => {
  const details = page.getByRole("main");
  const editBtn = details.getByRole("button", { name: "edit", exact: true });
  const saveBtn = page.getByRole("button", { name: "Save", exact: true });
  const cancelBtn = page.getByRole("button", { name: "Cancel" });
  const deleteBtn = page.getByRole("button", { name: "Delete" });
  const popup = page.getByRole("dialog");

  await step("open a new vault with one login", async () => {
    await createVault(page, vault);
    await unlockVault(page, vault);
    await addLogin(page, COW_SHOP);
  });

  await step("cancel keeps the old login", async () => {
    await editBtn.click();
    await expect(page.getByPlaceholder("Name", { exact: true })).toHaveValue(COW_SHOP.name);
    await fillLogin(page, { name: "Goat Shop" });
    await cancelBtn.click();
    await expect(details.getByRole("heading", { name: COW_SHOP.name })).toBeVisible();
  });

  await step("the name cant be removed", async () => {
    await editBtn.click();
    await fillLogin(page, { name: "" });
    await saveBtn.click();
    await expect(page.getByText("entry name is missing")).toBeVisible();
  });

  await step("change the name and username", async () => {
    await fillLogin(page, { name: "Milk Shop", username: "daisy" });
    await saveBtn.click();
    await expect(details.getByRole("heading", { name: "Milk Shop" })).toBeVisible();
    await expect(details.getByText("daisy", { exact: true })).toBeVisible();
    // the rest stays the same
    await expect(details.getByText(COW_SHOP.notes)).toBeVisible();
    // changed the old one and didnt add a second one
    await expect(page.getByText("All entries · 1", { exact: true })).toBeVisible();
    await expect(loginRow(page, "Milk Shop")).toBeVisible();
  });

  await step("a new login has nothing to delete", async () => {
    await page.getByRole("button", { name: "New entry" }).click();
    await expect(saveBtn).toBeVisible();
    await expect(deleteBtn).toHaveCount(0);
    await cancelBtn.click();
  });

  await step("delete asks first, cancel keeps the login", async () => {
    await editBtn.click();
    await deleteBtn.click();
    await expect(popup.getByRole("heading", { name: "Delete Milk Shop?" })).toBeVisible();
    await expect(popup).toContainText(vault);
    await popup.getByRole("button", { name: "Cancel" }).click();
    await expect(popup).toHaveCount(0);
    await expect(loginRow(page, "Milk Shop")).toBeVisible();
  });

  await step("delete closes the popup", async () => {
    await editBtn.click();
    await deleteBtn.click();
    await popup.getByRole("button", { name: "Delete" }).click();
    await expect(popup).toHaveCount(0);
    //TODO: check that the login is gone, the app only closes the popup for now
  });
});

test("pick and search logins", async ({ app: page, vault, step }) => {
  const details = page.getByRole("main");
  const search = page.getByPlaceholder("Search entries");

  await step("open a new vault with three logins", async () => {
    await createVault(page, vault);
    await unlockVault(page, vault);
    await addLogin(page, COW_SHOP);
    await addLogin(page, { name: "Barn Bank", url: "bank.example.com", username: "farmer" });
    await addLogin(page, { name: "Milk Mail", url: "mail.example.org", username: "daisy" });
    await expect(page.getByText("All entries · 3", { exact: true })).toBeVisible();
    await expect(loginRows(page)).toHaveCount(3);
  });

  await step("click a login to see it", async () => {
    for (const name of ["Milk Mail", "Barn Bank", COW_SHOP.name]) {
      await loginRow(page, name).click();
      await expect(details.getByRole("heading", { name })).toBeVisible();
    }
  });

  await step("the password gets hidden again when you pick another login", async () => {
    await details.getByRole("button", { name: "show", exact: true }).click();
    await expect(details.getByText(COW_SHOP.password, { exact: true })).toBeVisible();
    await loginRow(page, "Barn Bank").click();
    await loginRow(page, COW_SHOP.name).click();
    await expect(details.getByRole("heading", { name: COW_SHOP.name })).toBeVisible();
    await expect(details.getByText(COW_SHOP.password, { exact: true })).toHaveCount(0);
  });

  // [what you type, the only login that fits]
  const searches = [
    ["name", "BARN", "Barn Bank"], // upper and lower case dont matter
    ["username", "daisy", "Milk Mail"],
    ["website", "cowshop.example", COW_SHOP.name],
  ];
  for (const [field, text, name] of searches) {
    await step(`search by ${field}`, async () => {
      await search.fill(text);
      await expect(loginRows(page)).toHaveCount(1);
      await expect(loginRow(page, name)).toBeVisible();
    });
  }

  await step("a login from the search opens the right one", async () => {
    await search.fill("milk");
    await expect(loginRows(page)).toHaveCount(1);
    await loginRow(page, "Milk Mail").click();
    await expect(details.getByRole("heading", { name: "Milk Mail" })).toBeVisible();
  });

  await step("nothing fits, then clear the search", async () => {
    await search.fill("goat");
    await expect(loginRows(page)).toHaveCount(0);
    await search.fill("");
    await expect(loginRows(page)).toHaveCount(3);
  });
});
