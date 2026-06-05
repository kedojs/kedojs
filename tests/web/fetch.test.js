import { ReadableStream } from "@kedo/stream";
import { describe, expect, test } from "@kedo/test";

const BASE_URL = "https://httpbin.org";
const BASE_HTTP_URL = "http://httpbin.org";

describe("Fetch API", () => {
    describe("GET requests", () => {
        test("basic GET request", async () => {
            const response = await fetch(`${BASE_URL}/get`, {
                headers: { "User-Agent": "curl/8.7.1" },
            });
            expect(response.status).toBe(200);
            expect(response.headers instanceof Headers).toBeTruthy();

            const data = await response.json();
            expect(data.url).toBe(`${BASE_URL}/get`);
        });

        test("HTTP GET request", async () => {
            const response = await fetch(`${BASE_HTTP_URL}/get`, {
                headers: { "User-Agent": "curl/8.7.1" },
            });
            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.url).toBe(`${BASE_HTTP_URL}/get`);
        });

        test("HEAD request returns empty body", async () => {
            const response = await fetch(`${BASE_URL}/get`, { method: "HEAD" });
            expect(response.status).toBe(200);
            const text = await response.text();
            expect(text).toBe("");
        });
    });

    describe("POST/PUT/PATCH/DELETE requests", () => {
        test("POST with JSON body", async () => {
            const payload = { foo: "bar" };
            const response = await fetch(`${BASE_URL}/post`, {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify(payload),
            });

            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.json).toEqual(payload);
        });

        test("PUT request", async () => {
            const payload = { foo: "bar" };
            const response = await fetch(`${BASE_URL}/put`, {
                method: "PUT",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify(payload),
            });

            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.json).toEqual(payload);
        });

        test("PATCH request", async () => {
            const payload = { foo: "bar" };
            const response = await fetch(`${BASE_URL}/patch`, {
                method: "PATCH",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify(payload),
            });

            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.json).toEqual(payload);
        });

        test("DELETE request", async () => {
            const response = await fetch(`${BASE_URL}/delete`, { method: "DELETE" });
            expect(response.status).toBe(200);
            await response.json(); // consume body
        });
    });

    describe("headers", () => {
        test("custom request headers", async () => {
            const response = await fetch(`${BASE_URL}/headers`, {
                headers: { "X-Custom-Header": "TestValue" },
            });

            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.headers["X-Custom-Header"]).toBe("TestValue");
        });

        test("response headers", async () => {
            const response = await fetch(
                `${BASE_URL}/response-headers?X-Test-Header=TestValue`
            );
            expect(response.status).toBe(200);
            expect(response.headers.get("X-Test-Header")).toBe("TestValue");
        });

        test("custom Request object headers", async () => {
            const request = new Request(`${BASE_URL}/get`, {
                method: "GET",
                headers: { "X-Custom-Header": "TestValue" },
            });
            const response = await fetch(request);
            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.headers["X-Custom-Header"]).toBe("TestValue");
        });
    });

    describe("status codes", () => {
        test("404 Not Found", async () => {
            const response = await fetch(`${BASE_URL}/status/404`);
            expect(response.status).toBe(404);
        });
    });

    describe("redirects", () => {
        test("follows redirect by default", async () => {
            const response = await fetch(`${BASE_URL}/redirect/1`);
            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.url).toBe(`${BASE_URL}/get`);
        });

        test("manual redirect mode", async () => {
            const response = await fetch(`${BASE_URL}/redirect/1`, {
                redirect: "manual",
            });
            expect(response.status).toBe(302);
            expect(response.headers.get("Location")).toBe("/get");
        });
    });

    describe("abort and timeout", () => {
        test("AbortController aborts fetch", async () => {
            const controller = new AbortController();
            setTimeout(() => controller.abort(), 100);

            let threw = false;
            try {
                await fetch(`${BASE_URL}/delay/5`, { signal: controller.signal });
            } catch (err) {
                threw = true;
                expect(err instanceof DOMException).toBeTruthy();
            }
            expect(threw).toBeTruthy();
        });

        test("AbortSignal.timeout aborts fetch", async () => {
            let threw = false;
            try {
                await fetch(`${BASE_URL}/delay/2`, {
                    signal: AbortSignal.timeout(1000),
                });
            } catch (err) {
                threw = true;
                expect(err instanceof DOMException).toBeTruthy();
            }
            expect(threw).toBeTruthy();
        });
    });

    describe("error handling", () => {
        test("invalid URL throws TypeError", async () => {
            let threw = false;
            try {
                await fetch("ht!tp://invalid-url");
            } catch (err) {
                threw = true;
                expect(err instanceof TypeError).toBeTruthy();
            }
            expect(threw).toBeTruthy();
        });

        test("invalid method throws TypeError", async () => {
            let threw = false;
            try {
                await fetch(`${BASE_URL}/anything`, { method: "INVALID" });
            } catch (err) {
                threw = true;
                expect(err instanceof TypeError).toBeTruthy();
            }
            expect(threw).toBeTruthy();
        });
    });

    describe("body handling", () => {
        test("consumed Request body cannot be reused", async () => {
            const body = new ReadableStream({
                start(controller) {
                    controller.enqueue(new Uint8Array([1, 2, 3]));
                    controller.close();
                },
            });
            const request = new Request(`${BASE_URL}/post`, {
                method: "POST",
                body,
            });

            await fetch(request);

            let threw = false;
            try {
                await fetch(request);
            } catch (err) {
                threw = true;
                expect(err instanceof TypeError).toBeTruthy();
            }
            expect(threw).toBeTruthy();
        });

        test("consumed Response body throws on reuse", async () => {
            const response = await fetch(`${BASE_URL}/stream/10`);
            const reader = response.body.getReader();
            await reader.read();

            let threw = false;
            try {
                await response.text();
            } catch (err) {
                threw = true;
                expect(err instanceof TypeError).toBeTruthy();
            }
            expect(threw).toBeTruthy();
        });
    });

    describe("streaming", () => {
        test("stream JSON lines", async () => {
            const response = await fetch(`${BASE_URL}/stream/10`);
            const reader = response.body.getReader();

            let totalChunk = 0;
            const listItems = [];
            const decoder = new TextDecoder("utf-8");
            while (true) {
                const { done, value } = await reader.read();
                if (done) break;
                const jsonContext = decoder.decode(value).trim().split("\n");
                jsonContext.forEach((item) => {
                    totalChunk += 1;
                    listItems.push(JSON.parse(item));
                });
            }

            expect(totalChunk).toBe(10);
            expect(listItems.length).toBe(10);
        });

        test("stream bytes", async () => {
            const response = await fetch(`${BASE_URL}/stream-bytes/1024`);
            expect(response.status).toBe(200);

            const reader = response.body.getReader();
            let totalBytes = 0;
            while (true) {
                const { done, value } = await reader.read();
                if (done) break;
                totalBytes += value.length;
            }
            expect(totalBytes).toBe(1024);
        });
    });

    describe("response types", () => {
        test("text response", async () => {
            const response = await fetch(`${BASE_URL}/robots.txt`);
            expect(response.status).toBe(200);
            const text = await response.text();
            expect(text.includes("User-agent")).toBeTruthy();
        });

        test("JSON response", async () => {
            const response = await fetch(`${BASE_URL}/json`);
            expect(response.status).toBe(200);
            const data = await response.json();
            expect(data.slideshow).toBeDefined();
            expect(response.headers.get("Content-Type")).toBe("application/json");
        });

        test("media content (PNG image)", async () => {
            const response = await fetch(`${BASE_URL}/image/png`);
            expect(response.status).toBe(200);
            expect(response.headers.get("Content-Type")).toBe("image/png");
            const array = await response.arrayBuffer();
            expect(array instanceof ArrayBuffer).toBeTruthy();
        });
    });
});
