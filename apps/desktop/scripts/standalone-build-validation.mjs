const REQUIRED_EMBEDDED_MARKERS = ["index.html", "assets/index-"];

export function validateStandaloneConfig(config) {
  if (config?.build?.devUrl !== undefined) {
    throw new Error(
      "The standalone Tauri configuration must not contain build.devUrl",
    );
  }

  if (typeof config?.build?.frontendDist !== "string") {
    throw new Error(
      "The standalone Tauri configuration must define build.frontendDist",
    );
  }
}

export function validateStandaloneExecutable(executable) {
  if (!(executable instanceof Uint8Array) || executable.byteLength === 0) {
    throw new Error("The standalone desktop executable is empty");
  }

  const bytes = Buffer.from(executable);
  for (const marker of REQUIRED_EMBEDDED_MARKERS) {
    if (!bytes.includes(Buffer.from(marker, "utf8"))) {
      throw new Error(
        `The standalone desktop executable does not embed ${marker}`,
      );
    }
  }
}
