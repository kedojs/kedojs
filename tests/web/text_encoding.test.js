import { describe, expect, test } from "@kedo/test";

describe("TextDecoder", () => {
    test("basic UTF-8 decoding", () => {
        const decoder = new TextDecoder();
        const input = new Uint8Array([0x48, 0x65, 0x6c, 0x6c, 0x6f]); // "Hello"
        expect(decoder.decode(input)).toBe("Hello");
    });

    test("UTF-8 decoding with BOM (ignoreBOM: true)", () => {
        const decoder = new TextDecoder("utf-8", { ignoreBOM: true });
        const input = new Uint8Array([0xef, 0xbb, 0xbf, 0x48, 0x65, 0x6c, 0x6c, 0x6f]);
        expect(decoder.decode(input)).toBe("\uFEFFHello");
    });

    test("UTF-8 decoding with BOM (ignoreBOM: false)", () => {
        const decoder = new TextDecoder("utf-8", { ignoreBOM: false });
        const input = new Uint8Array([0xef, 0xbb, 0xbf, 0x48, 0x65, 0x6c, 0x6c, 0x6f]);
        expect(decoder.decode(input)).toBe("Hello");
    });

    test("invalid sequences in fatal mode throw TypeError", () => {
        const decoder = new TextDecoder("utf-8", { fatal: true });
        const input = new Uint8Array([0xff, 0xff, 0xff]);
        expect(() => decoder.decode(input)).toThrow();
    });

    test("invalid sequences in replacement mode", () => {
        const decoder = new TextDecoder("utf-8", { fatal: false });
        const input = new Uint8Array([0xef, 0xbf, 0xbd, 0xef, 0xbf, 0xbd, 0xef, 0xbf, 0xbd]);
        expect(decoder.decode(input)).toBe("\uFFFD\uFFFD\uFFFD");
    });

    test("empty input", () => {
        const decoder = new TextDecoder();
        expect(decoder.decode(new Uint8Array([]))).toBe("");
    });

    test("ArrayBuffer input", () => {
        const decoder = new TextDecoder();
        const buffer = new Uint8Array([0x48, 0x65, 0x6c, 0x6c, 0x6f]).buffer;
        expect(decoder.decode(buffer)).toBe("Hello");
    });

    test("DataView input", () => {
        const decoder = new TextDecoder();
        const buffer = new Uint8Array([0x48, 0x65, 0x6c, 0x6c, 0x6f]).buffer;
        const dataView = new DataView(buffer);
        expect(decoder.decode(dataView)).toBe("Hello");
    });

    test("stream decoding", () => {
        const decoder = new TextDecoder("utf-8", { fatal: false });
        const input1 = new Uint8Array([0x48, 0x65]); // "He"
        const input2 = new Uint8Array([0x6c, 0x6c, 0x6f]); // "llo"
        expect(decoder.decode(input1, { stream: true })).toBe("He");
        expect(decoder.decode(input2, { stream: true })).toBe("llo");
    });
});

describe("TextEncoder", () => {
    test("encode basic string", () => {
        const encoder = new TextEncoder();
        const output = encoder.encode("Hello");
        expect(output[0]).toBe(0x48);
        expect(output[1]).toBe(0x65);
        expect(output[2]).toBe(0x6c);
        expect(output[3]).toBe(0x6c);
        expect(output[4]).toBe(0x6f);
    });

    test("encode and decode roundtrip", () => {
        const encoder = new TextEncoder();
        const decoder = new TextDecoder();
        const encoded = encoder.encode("Hello");
        expect(decoder.decode(encoded)).toBe("Hello");
    });
});
