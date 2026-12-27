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

        test("body type is reflected in headers", () => {
            const response = new Response("Hello, world!");
            expect(response.headers.get("Content-Type")).toBe(
                "text/plain;charset=UTF-8",
            );
        });

        test("init content type is preserved", () => {
            const response = new Response("Hello, world!", {
                headers: { "Content-Type": "text/custom" },
            });
            expect(response.headers.get("Content-Type")).toBe("text/custom");
        });

        test("status code constraints", () => {
            expect(() => new Response(null, { status: 600 })).toThrow();
            expect(() => new Response(null, { status: 199 })).toThrow();
            expect(() => new Response(null, { status: 101 })).toThrow();
            expect(() => new Response(null, { status: 103 })).toThrow();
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

        test("redirect defaults to 302", () => {
            const response = Response.redirect("https://example.com");
            expect(response.status).toBe(302);
            expect(response.headers.get("Location")).toBe("https://example.com/");
        });
    });

    describe("clone", () => {
        test("clone copies default metadata without body", () => {
            const response = new Response();
            const clone = response.clone();

            expect(clone.type).toBe("default");
            expect(clone.url).toBe("");
            expect(clone.ok).toBeTruthy();
            expect(clone.status).toBe(200);
            expect(clone.statusText).toBe("");
            expect(clone.body).toBe(null);
            expect(clone.bodyUsed).toBeFalsy();
        });

        test("clone copies metadata, headers, and byte body", async () => {
            const response = new Response("Hello, world!", {
                status: 201,
                statusText: "Created",
                headers: { "test-header": "value" },
            });

            const clone = response.clone();

            expect(clone.status).toBe(201);
            expect(clone.statusText).toBe("Created");
            expect(clone.headers.get("test-header")).toBe("value");

            response.headers.delete("test-header");
            expect(clone.headers.get("test-header")).toBe("value");
            clone.headers.set("clone-header", "clone");
            expect(response.headers.get("clone-header")).toBe(null);

            expect(await response.text()).toBe("Hello, world!");
            expect(await clone.text()).toBe("Hello, world!");
        });

        test("clone tees ReadableStream body", async () => {
            const stream = new ReadableStream({
                start(controller) {
                    controller.enqueue(new TextEncoder().encode("Stream body"));
                    controller.close();
                },
            });
            const response = new Response(stream);

            const clone = response.clone();

            expect(response.bodyUsed).toBeFalsy();
            expect(clone.bodyUsed).toBeFalsy();
            expect(response.body).not.toBe(clone.body);
            expect(await response.text()).toBe("Stream body");
            expect(await clone.text()).toBe("Stream body");
        });

        test("clone copies typed-array chunks on cloned stream branch", async () => {
            const chunk = new Uint8Array([1, 2, 3]);
            const stream = new ReadableStream({
                start(controller) {
                    controller.enqueue(chunk);
                    controller.close();
                },
            });
            const response = new Response(stream);

            const clone = response.clone();
            const originalRead = await response.body.getReader().read();
            const cloneRead = await clone.body.getReader().read();

            expect(originalRead.value).toBe(chunk);
            expect(cloneRead.value).not.toBe(chunk);
            expect(cloneRead.value[0]).toBe(1);
            expect(cloneRead.value[1]).toBe(2);
            expect(cloneRead.value[2]).toBe(3);
        });

        test("clone rejects disturbed body", async () => {
            const response = new Response("Hello, world!");

            await response.text();
            expect(() => response.clone()).toThrow();
        });

        test("clone rejects locked stream body", () => {
            const stream = new ReadableStream({
                start(controller) {
                    controller.enqueue(new TextEncoder().encode("Stream body"));
                },
            });
            const response = new Response(stream);
            const reader = response.body.getReader();

            expect(() => response.clone()).toThrow();
            reader.releaseLock();
        });
    });

    describe("static methods", () => {
        test("Response.json()", async () => {
            const response = Response.json({ foo: "bar" });
            expect(response.headers.get("Content-Type")).toBe(
                "application/json",
            );
            const json = await response.json();
            expect(json).toEqual({ foo: "bar" });
        });

        test("Response.error()", () => {
            const response = Response.error();
            expect(response.status).toBe(0);
            expect(response.type).toBe("error");
            expect(() => response.headers.set("x-test", "value")).toThrow();
        });

        test("Response.redirect()", () => {
            const url = "https://example.com/";
            const response = Response.redirect(url, 302);
            expect(response.status).toBe(302);
            expect(response.headers.get("Location")).toBe(url);
            expect(() => response.headers.set("Location", "/next")).toThrow();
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
