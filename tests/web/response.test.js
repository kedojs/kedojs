import { ReadableStream } from "@kedo/stream";
import { describe, expect, test } from "@kedo/test";

describe("Response", () => {
    describe("constructor", () => {
        test("basic properties", () => {
            const response = new Response("Hello, world!", {
                status: 200,
                statusText: "OK",
                headers: { "Content-Type": "text/plain" },
            });

            expect(response.status).toBe(200);
            expect(response.statusText).toBe("OK");
            expect(response.type).toBe("default");
            expect(response.headers instanceof Headers).toBeTruthy();
            expect(response.url).toBe("");
            expect(response.headers.get("Content-Type")).toBe("text/plain");
        });

        test("status code constraints", () => {
            expect(() => new Response(null, { status: 600 })).toThrow();
            expect(() => new Response(null, { status: 199 })).toThrow();
        });

        test("status text constraints", () => {
            expect(() => new Response(null, { statusText: "Invalid\nText" })).toThrow();
        });

        test("null body status constraint", () => {
            expect(() => new Response("Body", { status: 204 })).toThrow();
        });
    });

    describe("body methods", () => {
        test("text()", async () => {
            const response = new Response("Hello, world!", {
                headers: { "Content-Type": "text/plain" },
            });
            const text = await response.text();
            expect(text).toBe("Hello, world!");
        });

        test("json()", async () => {
            const response = new Response(JSON.stringify({ foo: "bar" }), {
                headers: { "Content-Type": "application/json" },
            });
            const json = await response.json();
            expect(json).toEqual({ foo: "bar" });
        });

        test("arrayBuffer() from Uint8Array", async () => {
            const byteArray = new Uint8Array([1, 2, 3]);
            const response = new Response(byteArray);
            const bytes = await response.arrayBuffer();
            expect(new Uint8Array(bytes)).toEqual(byteArray);
        });

        test("arrayBuffer() from ArrayBuffer", async () => {
            const buffer = new Uint8Array([1, 2, 3]).buffer;
            const response = new Response(buffer);
            const arrayBuffer = await response.arrayBuffer();
            expect(arrayBuffer.byteLength).toBe(buffer.byteLength);
        });
    });

    describe("bodyUsed state", () => {
        test("bodyUsed is false before reading", () => {
            const response = new Response("Hello, world!");
            expect(response.bodyUsed).toBeFalsy();
        });

        test("bodyUsed is true after reading", async () => {
            const response = new Response("Hello, world!");
            await response.text();
            expect(response.bodyUsed).toBeTruthy();
        });
    });

    describe("redirected state", () => {
        test("not redirected initially", () => {
            const response = new Response(null);
            expect(response.redirected).toBeFalsy();
        });

        test("redirect static method", () => {
            const response = Response.redirect("https://example.com", 302);
            expect(response.status).toBe(302);
            expect(response.headers.get("Location")).toBe("https://example.com/");
        });
    });

    describe("clone", () => {
        test("clone throws not implemented", () => {
            const response = new Response("Hello, world!");
            expect(() => response.clone()).toThrow();
        });
    });

    describe("static methods", () => {
        test("Response.json()", async () => {
            const response = Response.json({ foo: "bar" });
            const json = await response.json();
            expect(json).toEqual({ foo: "bar" });
        });

        test("Response.error()", () => {
            const response = Response.error();
            expect(response.status).toBe(0);
            expect(response.type).toBe("error");
        });

        test("Response.redirect()", () => {
            const url = "https://example.com/";
            const response = Response.redirect(url, 302);
            expect(response.status).toBe(302);
            expect(response.headers.get("Location")).toBe(url);
        });
    });

    describe("ReadableStream body", () => {
        test("response with ReadableStream", async () => {
            const stream = new ReadableStream({
                start(controller) {
                    controller.enqueue(new TextEncoder().encode("Hello,"));
                    controller.enqueue(new TextEncoder().encode(" world!"));
                    controller.close();
                },
            });

            const response = new Response(stream);
            const text = await response.text();
            expect(text).toBe("Hello, world!");
        });
    });
});
