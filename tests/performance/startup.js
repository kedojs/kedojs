globalThis.__kedoStartupMarker = 1;

if (globalThis.__kedoStartupMarker !== 1) {
    throw new Error("startup marker was not installed");
}
