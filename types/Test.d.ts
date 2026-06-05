/**
 * TypeScript definitions for @kedo/test module
 */

declare module "@kedo/test" {
    /**
     * Test function type
     */
    type TestFunction = () => void | Promise<void>;

    /**
     * Hook function type
     */
    type HookFunction = () => void | Promise<void>;

    /**
     * Test result status
     */
    type TestStatus = "passed" | "failed" | "skipped" | "todo";

    /**
     * Individual test result
     */
    interface TestResult {
        name: string;
        status: TestStatus;
        error?: Error;
        duration: number;
        suite: string[];
    }

    /**
     * Test summary report
     */
    interface TestSummary {
        total: number;
        passed: number;
        failed: number;
        skipped: number;
        todo: number;
        duration: number;
        results: TestResult[];
    }

    /**
     * Expectation matchers
     */
    interface Expectation {
        toBe(expected: any): void;
        toEqual(expected: any): void;
        toBeNull(): void;
        toBeUndefined(): void;
        toBeDefined(): void;
        toBeTruthy(): void;
        toBeFalsy(): void;
        toBeInstanceOf(constructor: new (...args: any[]) => any): void;
        toBeArray(): void;
        toThrow(
            error?: string | RegExp | Error | (new (...args: any[]) => Error),
        ): void;
        toMatch(pattern: RegExp): void;
        toContain(item: any): void;
        toHaveLength(length: number): void;
        readonly resolves: AsyncExpectation;
        readonly rejects: AsyncExpectation;
        readonly not: NegatedExpectation;
    }

    /**
     * Async expectation matchers
     */
    interface AsyncExpectation {
        toBe(expected: any): Promise<void>;
        toEqual(expected: any): Promise<void>;
        toThrow(
            error?: string | RegExp | Error | (new (...args: any[]) => Error),
        ): Promise<void>;
    }

    /**
     * Negated expectation matchers
     */
    interface NegatedExpectation {
        toBe(expected: any): void;
        toEqual(expected: any): void;
        toBeNull(): void;
        toBeUndefined(): void;
        toBeTruthy(): void;
        toBeFalsy(): void;
        toThrow(): void;
        toMatch(pattern: RegExp): void;
        toContain(item: any): void;
    }

    /**
     * Mock function interface
     */
    interface MockFunction {
        (...args: any[]): any;
        mockReturnValue(value: any): this;
        mockImplementation(fn: (...args: any[]) => any): this;
        mockImplementationOnce(fn: (...args: any[]) => any): this;
        mockClear(): this;
        mockReset(): this;
        toHaveBeenCalled(): void;
        toHaveBeenCalledTimes(times: number): void;
        toHaveBeenCalledWith(...args: any[]): void;
        readonly mock: {
            calls: any[][];
            results: any[];
        };
    }

    /**
     * Skip utilities
     */
    interface SkipUtils {
        test(name: string, fn: TestFunction): void;
        it(name: string, fn: TestFunction): void;
        describe(name: string, fn: () => void): void;
    }

    /**
     * Only utilities
     */
    interface OnlyUtils {
        test(name: string, fn: TestFunction): void;
        it(name: string, fn: TestFunction): void;
        describe(name: string, fn: () => void): void;
    }

    /**
     * Mock utilities
     */
    interface MockUtils {
        fn(implementation?: (...args: any[]) => any): MockFunction;
    }

    /**
     * Core test functions
     */
    export function describe(name: string, fn: () => void): void;
    export const test: {
        (name: string, fn: TestFunction): void;
        skip: SkipUtils;
        only: OnlyUtils;
    };
    export const it: {
        (name: string, fn: TestFunction): void;
        skip: SkipUtils;
        only: OnlyUtils;
    };

    /**
     * Lifecycle hooks
     */
    export function beforeAll(fn: HookFunction): void;
    export function afterAll(fn: HookFunction): void;
    export function beforeEach(fn: HookFunction): void;
    export function afterEach(fn: HookFunction): void;

    /**
     * Expectation function
     */
    export function expect(actual: any): Expectation;

    /**
     * Skip utilities
     */
    // export const it.skip: SkipUtils;

    /**
     * Only utilities
     */
    // export const only: OnlyUtils;

    /**
     * Todo function
     */
    export function todo(name: string): void;

    /**
     * Mock utilities
     */
    export const mock: MockUtils;

    /**
     * Test runner
     */
    export function runTests(): Promise<TestSummary>;

    /**
     * Default export with all functions
     */
    const moduleDefault: {
        readonly describe: typeof describe;
        readonly test: typeof test;
        readonly it: typeof it;
        readonly beforeAll: typeof beforeAll;
        readonly afterAll: typeof afterAll;
        readonly beforeEach: typeof beforeEach;
        readonly afterEach: typeof afterEach;
        readonly expect: typeof expect;
        readonly todo: typeof todo;
        readonly mock: typeof mock;
        readonly runTests: typeof runTests;
    };

    export default moduleDefault;
}

declare module "@kedo:test/runner" {
    enum TestStatus {
        Passed = 0,
        Failed = 1,
        Skipped = 2,
        Todo = 3,
    }

    interface TestCase {
        name: String;
        timeout: number;
        status: TestStatus;
        duration: number;
        skip: boolean;
        only: boolean;
        todo: boolean;
    }

    interface ISuiteContext {
        name: String;
        tests: TestCase[];
        suites: ISuiteContext[];
    }

    class ExecutionContext {}

    export function op_execution_complete(
        exec: ExecutionContext,
        report: ISuiteContext,
    ): void;

    export const executionContext: ExecutionContext;
}
