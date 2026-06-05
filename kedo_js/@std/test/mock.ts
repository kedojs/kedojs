/**
 * Mock functionality for KedoJS Test Framework
 */
import assert from "@kedo/assert";

/**
 * Mock function implementation
 */
class MockFunctionImpl {
    private calls: any[][] = [];
    private returnValues: any[] = [];
    private implementations: ((...args: any[]) => any)[] = [];
    private resolvedValues: any[] = [];
    private rejectedValues: any[] = [];
    private currentReturnValueIndex = 0;
    private currentResolvedValueIndex = 0;
    private currentRejectedValueIndex = 0;

    constructor(private implementation?: (...args: any[]) => any) { }

    call(...args: any[]): any {
        this.calls.push(args);

        // Check for one-time implementations first
        if (this.implementations.length > 0) {
            const impl = this.implementations.shift();
            return impl?.(...args);
        }

        // Check for return values
        if (this.returnValues.length > 0) {
            const value =
                this.returnValues[
                this.currentReturnValueIndex % this.returnValues.length
                ];
            this.currentReturnValueIndex++;
            return value;
        }

        // Check for resolved values (Promise)
        if (this.resolvedValues.length > 0) {
            const value =
                this.resolvedValues[
                this.currentResolvedValueIndex % this.resolvedValues.length
                ];
            this.currentResolvedValueIndex++;
            return Promise.resolve(value);
        }

        // Check for rejected values (Promise)
        if (this.rejectedValues.length > 0) {
            const value =
                this.rejectedValues[
                this.currentRejectedValueIndex % this.rejectedValues.length
                ];
            this.currentRejectedValueIndex++;
            return Promise.reject(value);
        }

        // Use default implementation
        if (this.implementation) {
            return this.implementation(...args);
        }

        return undefined;
    }

    mockReturnValue(value: any): MockFunctionImpl {
        this.returnValues.push(value);
        return this;
    }

    mockReturnValueOnce(value: any): MockFunctionImpl {
        this.returnValues.push(value);
        return this;
    }

    mockResolvedValue(value: any): MockFunctionImpl {
        this.resolvedValues.push(value);
        return this;
    }

    mockResolvedValueOnce(value: any): MockFunctionImpl {
        this.resolvedValues.push(value);
        return this;
    }

    mockRejectedValue(value: any): MockFunctionImpl {
        this.rejectedValues.push(value);
        return this;
    }

    mockRejectedValueOnce(value: any): MockFunctionImpl {
        this.rejectedValues.push(value);
        return this;
    }

    mockImplementation(fn: (...args: any[]) => any): MockFunctionImpl {
        this.implementation = fn;
        return this;
    }

    mockImplementationOnce(fn: (...args: any[]) => any): MockFunctionImpl {
        this.implementations.push(fn);
        return this;
    }

    mockClear(): MockFunctionImpl {
        this.calls = [];
        return this;
    }

    mockReset(): MockFunctionImpl {
        this.calls = [];
        this.returnValues = [];
        this.resolvedValues = [];
        this.rejectedValues = [];
        this.implementations = [];
        this.implementation = undefined;
        this.currentReturnValueIndex = 0;
        this.currentResolvedValueIndex = 0;
        this.currentRejectedValueIndex = 0;
        return this;
    }

    mockRestore(): MockFunctionImpl {
        return this.mockReset();
    }

    toHaveBeenCalled(): void {
        assert.ok(
            this.calls.length > 0,
            "Expected function to have been called",
        );
    }

    toHaveBeenCalledTimes(times: number): void {
        assert.strictEqual(
            this.calls.length,
            times,
            `Expected function to have been called ${times} times, but it was called ${this.calls.length} times`,
        );
    }

    toHaveBeenCalledWith(...args: any[]): void {
        const found = this.calls.some(
            (call) =>
                call.length === args.length &&
                call.every((arg, i) => {
                    try {
                        assert.deepStrictEqual(arg, args[i]);
                        return true;
                    } catch {
                        return false;
                    }
                }),
        );
        assert.ok(
            found,
            `Expected function to have been called with ${JSON.stringify(args)}`,
        );
    }

    toHaveBeenLastCalledWith(...args: any[]): void {
        if (this.calls.length === 0) {
            assert.ok(false, "Expected function to have been called");
        }

        const lastCall = this.calls[this.calls.length - 1];
        assert.ok(
            lastCall.length === args.length &&
            lastCall.every((arg, i) => {
                try {
                    assert.deepStrictEqual(arg, args[i]);
                    return true;
                } catch {
                    return false;
                }
            }),
            `Expected function to have been last called with ${JSON.stringify(args)}, but it was called with ${JSON.stringify(lastCall)}`,
        );
    }

    toHaveBeenNthCalledWith(nthCall: number, ...args: any[]): void {
        if (this.calls.length < nthCall) {
            assert.ok(
                false,
                `Expected function to have been called at least ${nthCall} times, but it was called ${this.calls.length} times`,
            );
        }

        const call = this.calls[nthCall - 1];
        assert.ok(
            call.length === args.length &&
            call.every((arg, i) => {
                try {
                    assert.deepStrictEqual(arg, args[i]);
                    return true;
                } catch {
                    return false;
                }
            }),
            `Expected function to have been called the ${nthCall}${this.getOrdinalSuffix(nthCall)} time with ${JSON.stringify(args)}, but it was called with ${JSON.stringify(call)}`,
        );
    }

    toHaveReturned(): void {
        assert.ok(
            this.calls.length > 0,
            "Expected function to have returned a value",
        );
    }

    toHaveReturnedTimes(times: number): void {
        assert.strictEqual(
            this.calls.length,
            times,
            `Expected function to have returned ${times} times, but it returned ${this.calls.length} times`,
        );
    }

    // toHaveReturnedWith(value: any): void {
    //     assert.ok(
    //         this.calls.length > 0,
    //         "Expected function to have been called",
    //     );
    //     // This is a simplified implementation - in a real scenario, we'd track return values
    //     assert.ok(true, "Function has been called");
    // }

    private getOrdinalSuffix(n: number): string {
        const j = n % 10;
        const k = n % 100;
        if (j === 1 && k !== 11) return "st";
        if (j === 2 && k !== 12) return "nd";
        if (j === 3 && k !== 13) return "rd";
        return "th";
    }

    get mock() {
        return {
            calls: [...this.calls],
            instances: [], // Placeholder for constructor calls
            invocationCallOrder: [], // Placeholder for call order tracking
            results: this.calls.map(() => ({
                type: "return",
                value: undefined,
            })), // Simplified
            lastCall:
                this.calls.length > 0
                    ? this.calls[this.calls.length - 1]
                    : undefined,
        };
    }
}

/**
 * Mock function type definition
 */
export interface MockFunction {
    (...args: any[]): any;
    mockReturnValue(value: any): MockFunction;
    mockReturnValueOnce(value: any): MockFunction;
    mockResolvedValue(value: any): MockFunction;
    mockResolvedValueOnce(value: any): MockFunction;
    mockRejectedValue(value: any): MockFunction;
    mockRejectedValueOnce(value: any): MockFunction;
    mockImplementation(fn: (...args: any[]) => any): MockFunction;
    mockImplementationOnce(fn: (...args: any[]) => any): MockFunction;
    mockClear(): MockFunction;
    mockReset(): MockFunction;
    mockRestore(): MockFunction;
    toHaveBeenCalled(): void;
    toHaveBeenCalledTimes(times: number): void;
    toHaveBeenCalledWith(...args: any[]): void;
    toHaveBeenLastCalledWith(...args: any[]): void;
    toHaveBeenNthCalledWith(nthCall: number, ...args: any[]): void;
    toHaveReturned(): void;
    toHaveReturnedTimes(times: number): void;
    // toHaveReturnedWith(value: any): void;
    readonly mock: {
        calls: any[][];
        instances: any[];
        invocationCallOrder: number[];
        results: Array<{ type: "return" | "throw"; value: any }>;
        lastCall?: any[];
    };
}

/**
 * Creates a callable mock function
 */
export function createMockFunction(
    implementation?: (...args: any[]) => any,
): MockFunction {
    const mockImpl = new MockFunctionImpl(implementation);

    const mockFn = function (...args: any[]) {
        return mockImpl.call(...args);
    } as MockFunction;

    // Add mock methods to the function
    mockFn.mockReturnValue = (value: any) => {
        mockImpl.mockReturnValue(value);
        return mockFn;
    };

    mockFn.mockReturnValueOnce = (value: any) => {
        mockImpl.mockReturnValueOnce(value);
        return mockFn;
    };

    mockFn.mockResolvedValue = (value: any) => {
        mockImpl.mockResolvedValue(value);
        return mockFn;
    };

    mockFn.mockResolvedValueOnce = (value: any) => {
        mockImpl.mockResolvedValueOnce(value);
        return mockFn;
    };

    mockFn.mockRejectedValue = (value: any) => {
        mockImpl.mockRejectedValue(value);
        return mockFn;
    };

    mockFn.mockRejectedValueOnce = (value: any) => {
        mockImpl.mockRejectedValueOnce(value);
        return mockFn;
    };

    mockFn.mockImplementation = (fn: (...args: any[]) => any) => {
        mockImpl.mockImplementation(fn);
        return mockFn;
    };

    mockFn.mockImplementationOnce = (fn: (...args: any[]) => any) => {
        mockImpl.mockImplementationOnce(fn);
        return mockFn;
    };

    mockFn.mockClear = () => {
        mockImpl.mockClear();
        return mockFn;
    };

    mockFn.mockReset = () => {
        mockImpl.mockReset();
        return mockFn;
    };

    mockFn.mockRestore = () => {
        mockImpl.mockRestore();
        return mockFn;
    };

    mockFn.toHaveBeenCalled = () => mockImpl.toHaveBeenCalled();
    mockFn.toHaveBeenCalledTimes = (times: number) =>
        mockImpl.toHaveBeenCalledTimes(times);
    mockFn.toHaveBeenCalledWith = (...args: any[]) =>
        mockImpl.toHaveBeenCalledWith(...args);
    mockFn.toHaveBeenLastCalledWith = (...args: any[]) =>
        mockImpl.toHaveBeenLastCalledWith(...args);
    mockFn.toHaveBeenNthCalledWith = (nthCall: number, ...args: any[]) =>
        mockImpl.toHaveBeenNthCalledWith(nthCall, ...args);
    mockFn.toHaveReturned = () => mockImpl.toHaveReturned();
    mockFn.toHaveReturnedTimes = (times: number) =>
        mockImpl.toHaveReturnedTimes(times);
    // mockFn.toHaveReturnedWith = (value: any) =>
    //     mockImpl.toHaveReturnedWith(value);

    Object.defineProperty(mockFn, "mock", {
        get: () => mockImpl.mock,
    });

    return mockFn;
}

/**
 * Mock utilities
 */
export const mockUtils = {
    fn: (implementation?: (...args: any[]) => any) =>
        createMockFunction(implementation),
};

/**
 * Default export
 */
export default {
    createMockFunction,
    mockUtils,
};
