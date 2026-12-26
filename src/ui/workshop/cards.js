// Only adjust pagination for the embedded site's public Crosshair X listing.
// Search, tags, ordering and access stay under the site's control.
(() => {
  if (location.origin !== "https://mod.io" || location.pathname !== "/g/crosshair-x/m") return;
  const offset = MIRA_OFFSET;
  const open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function(method, address, ...args) {
    const url = new URL(address, location.href);
    if (method.toUpperCase() !== "GET" || url.origin !== location.origin ||
        url.pathname !== "/v1/games/@crosshair-x/mods" || !url.searchParams.has("_offset")) {
      return open.call(this, method, address, ...args);
    }
    url.searchParams.set("_offset", String(offset));
    url.searchParams.set("_limit", "30");
    this.addEventListener("load", () => {
      if (this.status !== 200) return;
      const page = this.responseType === "json" ? this.response : JSON.parse(this.responseText);
      if (page.result_offset !== offset || !Array.isArray(page.data)) return;
      window.miraPage = {
        offset: page.result_offset, count: page.result_total,
        rows: page.data.slice(0, 30).map(item =>
          [item.name_id, item.name, item.logo?.thumb_320x180 || ""])
      };
    }, {once: true});
    return open.call(this, method, url.href, ...args);
  };
})();
