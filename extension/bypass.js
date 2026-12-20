// Only trusted Alt-clicks on direct links create a one-shot exception.
// Do not change navigation, install page UI or read unrelated page content.
document.addEventListener("click", (event) => {
  if (!event.isTrusted || !event.altKey) return;
  const link = event.composedPath().find((node) => node instanceof HTMLAnchorElement);
  if (link && /^https?:\/\//i.test(link.href)) {
    chrome.runtime.sendMessage({ type: "bypass_once", url: link.href }, () => void chrome.runtime.lastError);
  }
}, true);
