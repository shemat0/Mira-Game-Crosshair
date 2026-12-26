// The public mod.io gallery appends cards to its scroll region in groups of 30.
(() => {
  if (location.origin !== "https://mod.io" || location.pathname !== "/g/crosshair-x/m") return null;
  const start = (PAGE_NUMBER - 1) * 30;
  const header = document.body?.innerText.split("\n").find(x => /^\d[\d\s,]*(?: of [\d\s,]+)? crosshairs?$/i.test(x.trim()));
  if (!header) return null;
  const count = Number(header.trim().split(/ of | crosshair/i)[0].replace(/\D/g, ""));
  const cards = [...document.links].filter(a => a.pathname.startsWith("/g/crosshair-x/m/") && a.querySelector("img"));
  if (cards.length < Math.min(count, start + 30)) {
    const list = document.querySelector(".scroll-region");
    if (list) list.scrollTop = list.scrollHeight;
    return null;
  }
  return {count, rows: cards.slice(start, start + 30).map(a => {
    const img = a.querySelector("img");
    return [a.pathname.split("/").pop(), img.alt || a.innerText.split("\n")[0], img.src];
  })};
})()
