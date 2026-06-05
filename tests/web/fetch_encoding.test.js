import { describe, expect, test } from "@kedo/test";

const BASE_URL = "https://httpbin.org";

describe("Fetch Encoding", () => {
    test("gzip encoding", async () => {
        const response = await fetch(`${BASE_URL}/gzip`);
        expect(response.status).toBe(200);
        const data = await response.json();
        expect(data.gzipped).toBe(true);
        expect(data.headers["Accept-Encoding"]).toBe("gzip, deflate, zstd, br");
        expect(response.headers.get("Content-Encoding")).toBe("gzip");
    });

    test("deflate encoding", async () => {
        const response = await fetch(`${BASE_URL}/deflate`);
        expect(response.status).toBe(200);
        const data = await response.json();
        expect(data.deflated).toBe(true);
        expect(data.headers["Accept-Encoding"]).toBe("gzip, deflate, zstd, br");
        expect(response.headers.get("Content-Encoding")).toBe("deflate");
    });

    test("zstd encoding", async () => {
        const response = await fetch(`${BASE_URL}/zstd`);
        expect(response.status).toBe(200);
        const data = await response.json();
        expect(data.zstd).toBe(true);
        expect(data.headers["Accept-Encoding"]).toBe("gzip, deflate, zstd, br");
        expect(response.headers.get("Content-Encoding")).toBe("zstd");
    });

    test("brotli encoding", async () => {
        const response = await fetch(`${BASE_URL}/brotli`);
        expect(response.status).toBe(200);
        const data = await response.json();
        expect(data.brotli).toBe(true);
        expect(data.headers["Accept-Encoding"]).toBe("gzip, deflate, zstd, br");
        expect(response.headers.get("Content-Encoding")).toBe("br");
    });
});
