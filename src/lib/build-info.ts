export const APP_VERSION: string =
  typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "dev";

/** The release workflow's build number (the N of a `windows-v<version>-<N>` release); 0 for a
 *  build made anywhere else. */
export const APP_BUILD: number = typeof __APP_BUILD__ === "number" ? __APP_BUILD__ : 0;

/** The version as Settings shows it: "1.3.0.14" (version, then build number), or "1.3.0". */
export const APP_VERSION_LABEL: string = APP_BUILD > 0 ? `${APP_VERSION}.${APP_BUILD}` : APP_VERSION;

export const IS_BETA_BUILD: boolean =
  typeof __IS_BETA_BUILD__ !== "undefined" ? __IS_BETA_BUILD__ : true;
