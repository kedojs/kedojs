import { asyncOp } from "@kedo/utils";
import { ReadableStream } from "@kedo:int/std/stream";
import { op_read_decoded_stream } from "@kedo:op/web";

const _request = Symbol("[request]");
const _response = Symbol("[response]");
const _requestBody = Symbol("[requestBody]");
const _responseBody = Symbol("[responseBody]");
const _internalHeaders = Symbol("[internalHeaders]");
const _illegalConstructor = Symbol("[illegalConstructor]");
const _headers = Symbol("[headers]");
const _signal = Symbol("[signal]");

const NORMALIZED_HTTP_METHODS = {
    DELETE: "DELETE",
    POST: "POST",
    GET: "GET",
    PUT: "PUT",
    OPTIONS: "OPTIONS",
    HEAD: "HEAD",
};

const FORBIDDEN_HTTP_METHODS = new Set(["CONNECT", "TRACE", "TRACK"]);

const HTTP_METHOD_TOKEN_REGEXP = /^[a-zA-Z0-9!#$%&'*+\-.^_`|~]+$/;

function normalizeHTTPMethod(method: string): string {
    if (!HTTP_METHOD_TOKEN_REGEXP.test(method)) {
        throw new TypeError("Invalid method.");
    }

    const upperMethod = method.toUpperCase();
    if (FORBIDDEN_HTTP_METHODS.has(upperMethod)) {
        throw new TypeError("Invalid method.");
    }

    return (
        NORMALIZED_HTTP_METHODS[
            upperMethod as keyof typeof NORMALIZED_HTTP_METHODS
        ] ?? method
    );
}

function isSimpleHTTPMethod(method: string): boolean {
    return method === "GET" || method === "HEAD" || method === "POST";
}

function isExtractedBody(body: any): body is ExtractedBody {
    return !(body instanceof Uint8Array);
}

// TODO: Move this to a the int stream module
// we need to also optimize this function
function decodedStreamToReadableStream(
    responseStream: DecodedBodyStream,
): ReadableStream {
    // instantiate a new ReadableStream object wiht the pull function to read from the response stream to a ReadableStream
    return new ReadableStream({
        type: "bytes",
        async pull(controller) {
            const chunk = await asyncOp(op_read_decoded_stream, responseStream);
            if (chunk) {
                controller.enqueue(chunk);
            } else {
                controller.close();
            }
        },
    });
}

export {
    _headers,
    _illegalConstructor,
    _internalHeaders,
    _request,
    _requestBody,
    _response,
    _responseBody,
    _signal,
    decodedStreamToReadableStream,
    isSimpleHTTPMethod,
    isExtractedBody,
    normalizeHTTPMethod,
};
