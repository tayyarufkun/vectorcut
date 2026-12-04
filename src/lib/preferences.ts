export interface AppPreferences {
  language: "en" | "tr";
  centerlineSuffix: string;
  outlineSuffix: string;
  outerSuffix: string;
  defaultCorners: "sharp" | "smooth";
  defaultThreshold: number;
  defaultAutoCrop: boolean;
  defaultAddFrame: boolean;
  defaultOnlyOuter: boolean;
  defaultContourLevel: number;
}

const STORAGE_KEY = "vectorcut_preferences_v1";

export const defaultPreferences: AppPreferences = {
  language: "en",
  centerlineSuffix: "_centerline",
  outlineSuffix: "_outline",
  outerSuffix: "_silhouette",
  defaultCorners: "sharp",
  defaultThreshold: 210,
  defaultAutoCrop: true,
  defaultAddFrame: false,
  defaultOnlyOuter: false,
  defaultContourLevel: 100,
};

export function loadPreferences(): AppPreferences {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      const merged = { ...defaultPreferences, ...parsed };
      if (parsed.defaultContourLevel === undefined && parsed.defaultOnlyOuter === true) {
        merged.defaultContourLevel = 0;
      }
      return merged;
    }
  } catch (e) {
    console.warn("Preferences could not be loaded from localStorage:", e);
  }
  return { ...defaultPreferences };
}

export function savePreferences(prefs: AppPreferences): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch (e) {
    console.error("Preferences could not be saved to localStorage:", e);
  }
}
