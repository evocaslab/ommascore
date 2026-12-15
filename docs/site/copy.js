// The copy button of each code block. Without JavaScript the buttons stay hidden.
const status = document.getElementById("copied");

for (const button of document.querySelectorAll("button.copy")) {
  button.hidden = false;
  button.addEventListener("click", async () => {
    const code = button.closest(".code").querySelector("code");
    let said = "Copied";
    try {
      await navigator.clipboard.writeText(code.textContent);
    } catch {
      // No clipboard (not a secure page, or refused): select the text so it can be copied by hand.
      globalThis.getSelection().selectAllChildren(code);
      said = "Selected: copy it with the keyboard";
    }
    status.textContent = said;
    button.textContent = said === "Copied" ? said : "Selected";
    setTimeout(() => {
      button.textContent = "Copy";
      status.textContent = "";
    }, 2000);
  });
}
