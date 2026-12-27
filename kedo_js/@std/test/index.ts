/**
 * KedoJS Testing Framework
 *
 * A Jest/Vitest-inspired testing library for KedoJS.
 *
 * Usage (no manual runTests() call needed when using `kedo test`):
 *
 *   import { describe, test, expect } from "@kedo/test";
 *
 *   describe("math", () => {
 *     test("addition", () => {
 *       expect(1 + 1).toBe(2);
 *     });
 *   });
 *
 * When running via `kedo test`, the runtime will call
 * `globalThis.__kedoRunTests()` automatically after module evaluation.
 *
 * For standalone execution via `kedo run`, call `runTests()` at the bottom.
 */
import {
    __kedoTestComplete,
} from "@kedo:test/runner";
import { expect } from "./expect";
import { createMockFunction } from "./mock";

export { expect };

const kedoMockObj = {
    fn: (implementation?: (...args: any[]) => any) =>
        createMockFunction(implementation),
};

// ─── Types ───

type TestFunction = () => void | Promise<void>;
type HookFunction = () => void | Promise<void>;

interface TestContext {
    name: string;
    fn: TestFunction;
    timeout: number;
    skip: boolean;
    only: boolean;
    todo: boolean;
}

interface SuiteContext {
    name: string;
    tests: TestContext[];
    suites: SuiteContext[];
    beforeAllHooks: HookFunction[];
    afterAllHooks: HookFunction[];
    beforeEachHooks: HookFunction[];
    afterEachHooks: HookFunction[];
    parent?: SuiteContext;
}

// ─── Result types sent back to Rust ───

/** Status enum values matching Rust TestStatus */
const TestStatus = {
    Passed: 0,
    Failed: 1,
    Skipped: 2,
    Todo: 3,
} as const;

interface TestResultReport {
    name: string;
    status: number;
    duration: number;
    error?: { message: string; stack?: string };
}

interface SuiteResultReport {
    name: string;
    tests: TestResultReport[];
    suites: SuiteResultReport[];
    duration: number;
}

interface TestSummary {
    total: number;
    passed: number;
    failed: number;
    skipped: number;
    todo: number;
    duration: number;
    results: TestResultReport[];
}

interface RuntimeTestOptions {
    filter?: string | null;
    timeout?: number;
}

function runtimeTestOptions(): RuntimeTestOptions {
    const options = (globalThis as any).__kedoTestOptions;
    if (!options || typeof options !== "object") {
        return {};
    }

    return {
        filter: typeof options.filter === "string" ? options.filter : null,
        timeout: Number.isFinite(options.timeout) && options.timeout > 0
            ? options.timeout
            : undefined,
    };
}

// ─── Test Runner Engine ───

class TestRunner {
    private currentSuite: SuiteContext;
    private rootSuite: SuiteContext;
    private hasOnly: boolean = false;
    private results: TestResultReport[] = [];
    private startTime: number = 0;
    private filter: string | null;
    private defaultTimeout: number;

    constructor() {
        const options = runtimeTestOptions();
        this.rootSuite = {
            name: "root",
            tests: [],
            suites: [],
            beforeAllHooks: [],
            afterAllHooks: [],
            beforeEachHooks: [],
            afterEachHooks: [],
        };
        this.currentSuite = this.rootSuite;
        this.filter = options.filter ?? null;
        this.defaultTimeout = options.timeout ?? 5000;
    }

    // ─── Registration API (synchronous, called at import time) ───

    describe(name: string, fn: () => void): void {
        const suite: SuiteContext = {
            name,
            tests: [],
            suites: [],
            beforeAllHooks: [],
            afterAllHooks: [],
            beforeEachHooks: [],
            afterEachHooks: [],
            parent: this.currentSuite,
        };

        this.currentSuite.suites.push(suite);
        const previousSuite = this.currentSuite;
        this.currentSuite = suite;

        try {
            fn();
        } finally {
            this.currentSuite = previousSuite;
        }
    }

    test(
        name: string,
        fn: TestFunction,
        options: {
            skip?: boolean;
            only?: boolean;
            todo?: boolean;
            timeout?: number;
        } = {},
    ): void {
        if (options.only) {
            this.hasOnly = true;
        }

        this.currentSuite.tests.push({
            name,
            fn,
            timeout: options.timeout ?? this.defaultTimeout,
            skip: options.skip || false,
            only: options.only || false,
            todo: options.todo || false,
        });
    }

    beforeAll(fn: HookFunction): void {
        this.currentSuite.beforeAllHooks.push(fn);
    }

    afterAll(fn: HookFunction): void {
        this.currentSuite.afterAllHooks.push(fn);
    }

    beforeEach(fn: HookFunction): void {
        this.currentSuite.beforeEachHooks.push(fn);
    }

    afterEach(fn: HookFunction): void {
        this.currentSuite.afterEachHooks.push(fn);
    }

    // ─── Execution Engine ───

    private async runHooks(hooks: HookFunction[]): Promise<void> {
        for (const hook of hooks) {
            await hook();
        }
    }

    private getSuitePath(suite: SuiteContext): string[] {
        const path: string[] = [];
        let current: SuiteContext | undefined = suite;
        while (current && current !== this.rootSuite) {
            path.unshift(current.name);
            current = current.parent;
        }
        return path;
    }

    private async runHooksForSuite(
        suite: SuiteContext,
        type: "beforeEach" | "afterEach",
    ): Promise<void> {
        const hooks =
            type === "beforeEach"
                ? suite.beforeEachHooks
                : suite.afterEachHooks;

        if (suite.parent && suite.parent !== this.rootSuite) {
            if (type === "beforeEach") {
                await this.runHooksForSuite(suite.parent, type);
                await this.runHooks(hooks);
            } else {
                await this.runHooks(hooks);
                await this.runHooksForSuite(suite.parent, type);
            }
        } else {
            await this.runHooks(hooks);
        }
    }

    private async runWithTimeout<T>(
        fn: () => T | Promise<T>,
        timeout: number,
    ): Promise<T> {
        return new Promise((resolve, reject) => {
            const timer = setTimeout(() => {
                reject(new Error(`Test timeout after ${timeout}ms`));
            }, timeout);

            Promise.resolve(fn()).then(
                (result) => {
                    clearTimeout(timer);
                    resolve(result);
                },
                (error) => {
                    clearTimeout(timer);
                    reject(error);
                },
            );
        });
    }

    private async runTest(
        testCtx: TestContext,
        suite: SuiteContext,
    ): Promise<TestResultReport> {
        const suitePath = this.getSuitePath(suite);
        const fullName =
            suitePath.length > 0
                ? `${suitePath.join(" > ")} > ${testCtx.name}`
                : testCtx.name;

        if (testCtx.todo) {
            return { name: fullName, status: TestStatus.Todo, duration: 0 };
        }

        if (testCtx.skip || (this.hasOnly && !testCtx.only)) {
            return { name: fullName, status: TestStatus.Skipped, duration: 0 };
        }

        if (this.filter && !fullName.includes(this.filter)) {
            return { name: fullName, status: TestStatus.Skipped, duration: 0 };
        }

        const startTime = Date.now();

        try {
            await this.runHooksForSuite(suite, "beforeEach");
            await this.runWithTimeout(testCtx.fn, testCtx.timeout);
            await this.runHooksForSuite(suite, "afterEach");

            return {
                name: fullName,
                status: TestStatus.Passed,
                duration: Date.now() - startTime,
            };
        } catch (err: any) {
            return {
                name: fullName,
                status: TestStatus.Failed,
                duration: Date.now() - startTime,
                error: {
                    message: err instanceof Error ? err.message : String(err),
                    stack: err instanceof Error ? err.stack : undefined,
                },
            };
        }
    }

    private async runSuite(suite: SuiteContext): Promise<SuiteResultReport> {
        const suiteStart = Date.now();
        const testResults: TestResultReport[] = [];
        const nestedSuiteResults: SuiteResultReport[] = [];

        // Run beforeAll hooks
        for (const hook of suite.beforeAllHooks) {
            await hook();
        }

        try {
            // Run tests
            for (const testCtx of suite.tests) {
                const result = await this.runTest(testCtx, suite);
                testResults.push(result);
                this.results.push(result);
            }

            // Run nested suites
            for (const nestedSuite of suite.suites) {
                const nestedResult = await this.runSuite(nestedSuite);
                nestedSuiteResults.push(nestedResult);
            }
        } finally {
            // Run afterAll hooks
            for (const hook of suite.afterAllHooks) {
                await hook();
            }
        }

        return {
            name: suite.name,
            tests: testResults,
            suites: nestedSuiteResults,
            duration: Date.now() - suiteStart,
        };
    }

    async run(): Promise<SuiteResultReport> {
        this.startTime = Date.now();
        this.results = [];

        try {
            return await this.runSuite(this.rootSuite);
        } catch (error: any) {
            console.error("Test runner error:", error);
            return {
                name: "root",
                tests: [],
                suites: [],
                duration: Date.now() - this.startTime,
            };
        }
    }

    getResults(): TestResultReport[] {
        return this.results;
    }

    generateSummary(duration: number): TestSummary {
        return {
            total: this.results.length,
            passed: this.results.filter((r) => r.status === TestStatus.Passed).length,
            failed: this.results.filter((r) => r.status === TestStatus.Failed).length,
            skipped: this.results.filter((r) => r.status === TestStatus.Skipped).length,
            todo: this.results.filter((r) => r.status === TestStatus.Todo).length,
            duration,
            results: this.results,
        };
    }
}

// ─── Global test runner instance ───

const testRunner = new TestRunner();

// ─── Public API ───

function describe(name: string, fn: () => void): void {
    testRunner.describe(name, fn);
}

function test(name: string, fn: TestFunction): void {
    testRunner.test(name, fn);
}

function it(name: string, fn: TestFunction): void {
    testRunner.test(name, fn);
}

function beforeAll(fn: HookFunction): void {
    testRunner.beforeAll(fn);
}

function afterAll(fn: HookFunction): void {
    testRunner.afterAll(fn);
}

function beforeEach(fn: HookFunction): void {
    testRunner.beforeEach(fn);
}

function afterEach(fn: HookFunction): void {
    testRunner.afterEach(fn);
}

it.only = (name: string, fn: TestFunction): void => {
    testRunner.test(name, fn, { only: true });
};

it.skip = (name: string, fn: TestFunction): void => {
    testRunner.test(name, fn, { skip: true });
};

test.only = (name: string, fn: TestFunction): void => {
    testRunner.test(name, fn, { only: true });
};

test.skip = (name: string, fn: TestFunction): void => {
    testRunner.test(name, fn, { skip: true });
};

function todo(name: string): void {
    testRunner.test(name, () => { }, { todo: true });
}

// ─── Register globals ───

function setup_global(key: string, value: any): void {
    (globalThis as any)[key] = value;
}

setup_global("describe", describe);
setup_global("test", test);
setup_global("it", it);
setup_global("beforeAll", beforeAll);
setup_global("afterAll", afterAll);
setup_global("beforeEach", beforeEach);
setup_global("afterEach", afterEach);
setup_global("expect", expect);
setup_global("todo", todo);

Kedo.mock = kedoMockObj;

// ─── Execution trigger ───

/**
 * Execute all registered tests and send results to the Rust host.
 *
 * When using `kedo test`, the Rust runner calls `globalThis.__kedoRunTests()`
 * after the test file has been evaluated. This triggers async execution
 * through the event loop.
 *
 * When using `kedo run`, call `runTests()` at the bottom of the test file.
 */
async function executeTests(): Promise<SuiteResultReport> {
    const suiteResult = await testRunner.run();
    // Send results back to Rust host (if available)
    if (typeof __kedoTestComplete === "function") {
        __kedoTestComplete(suiteResult);
    }
    return suiteResult;
}

/**
 * For standalone use with `kedo run`.
 * Returns a summary for manual inspection.
 */
function runTests(): Promise<TestSummary> {
    return (async () => {
        const suiteResult = await testRunner.run();

        // Also send to Rust if available
        if (typeof __kedoTestComplete === "function") {
            __kedoTestComplete(suiteResult);
        }

        const summary = testRunner.generateSummary(suiteResult.duration);
        return summary;
    })();
}

// Register the auto-execution entry point for `kedo test`
(globalThis as any).__kedoRunTests = () => {
    executeTests().catch((error: any) => {
        console.error("Fatal test runner error:", error);
    });
};

// ─── Exports ───

export {
    afterAll, afterEach, beforeAll, beforeEach, describe, it, kedoMockObj as mock,
    runTests, test, todo
};
