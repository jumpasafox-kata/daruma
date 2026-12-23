(() => {
  "use strict";

  const LOCALES = ["en", "ru", "zh-Hans", "es", "fr", "ar"];
  const STORAGE_KEY = "daruma.site.locale";
  const select = document.getElementById("site-language");
  const cache = {};

  function normalize(code) {
    if (!code) return null;
    const lower = String(code).toLowerCase();
    if (lower === "zh" || lower.startsWith("zh-")) return "zh-Hans";
    const base = lower.split("-")[0];
    return LOCALES.includes(base) ? base : null;
  }

  function detect() {
    try {
      const saved = normalize(localStorage.getItem(STORAGE_KEY));
      if (saved) return saved;
    } catch (error) {
      /* storage can be blocked; fall through to browser languages */
    }
    const list =
      navigator.languages && navigator.languages.length
        ? navigator.languages
        : [navigator.language];
    for (const code of list) {
      const hit = normalize(code);
      if (hit) return hit;
    }
    return "en";
  }

  async function load(locale) {
    if (!cache[locale]) {
      const response = await fetch(`/i18n/${locale}.json`);
      if (!response.ok) throw new Error(`i18n load failed: ${locale}`);
      cache[locale] = await response.json();
    }
    return cache[locale];
  }

  function apply(locale, dict) {
    const t = (key) =>
      Object.prototype.hasOwnProperty.call(dict, key) ? dict[key] : null;

    document.documentElement.lang = locale;
    document.documentElement.dir = locale === "ar" ? "rtl" : "ltr";

    const title = t("meta.title");
    if (title) document.title = title;

    const description = t("meta.description");
    const meta = document.querySelector('meta[name="description"]');
    if (description && meta) meta.setAttribute("content", description);

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const value = t(el.dataset.i18n);
      if (value !== null) el.textContent = value;
    });
    document.querySelectorAll("[data-i18n-html]").forEach((el) => {
      const value = t(el.dataset.i18nHtml);
      if (value !== null) el.innerHTML = value;
    });
    document.querySelectorAll("[data-i18n-aria-label]").forEach((el) => {
      const value = t(el.dataset.i18nAriaLabel);
      if (value !== null) el.setAttribute("aria-label", value);
    });
    document.querySelectorAll("[data-i18n-alt]").forEach((el) => {
      const value = t(el.dataset.i18nAlt);
      if (value !== null) el.setAttribute("alt", value);
    });
  }

  async function setLocale(locale) {
    let dict = null;
    try {
      dict = await load(locale);
    } catch (error) {
      if (locale !== "en") {
        locale = "en";
        dict = await load("en").catch(() => null);
      }
    }
    if (dict) apply(locale, dict);
    if (select) select.value = locale;
  }

  if (!select) return;

  select.value = detect();
  select.addEventListener("change", () => {
    const locale = normalize(select.value) || "en";
    try {
      localStorage.setItem(STORAGE_KEY, locale);
    } catch (error) {
      /* storage can be blocked; the switch still works for this page view */
    }
    setLocale(locale);
  });

  setLocale(select.value);
})();
