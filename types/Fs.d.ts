declare module "@kedo/fs" {
    /**
     * Represents a directory entry and provides information about its type and parent location.
     *
     * @property name - The name of the directory entry.
     * @property isFile - Indicates whether the entry is a file.
     * @property isDir - Indicates whether the entry is a directory.
     * @property isSymlink - Indicates whether the entry is a symbolic link.
     * @property parentPath - The path of the parent directory containing this entry.
     */
    export class DirEntry {
        constructor(
            name: string,
            isFile: boolean,
            isDir: boolean,
            isSymlink: boolean,
            parentPath: string,
        );
        readonly name: string;
        readonly isFile: boolean;
        readonly isDir: boolean;
        readonly isSymlink: boolean;
        readonly parentPath: string;
    }

    export function readFileSync(path: string): string;
    export function readDirSync(path: string): DirEntry[];
    export function writeFileSync(path: string, data: string): void;
    export function removeSync(path: string, recursive?: boolean): void;
    export function readFile(path: string): Promise<string>;
    export function writeFile(path: string, data: string): Promise<void>;
    export function readDir(path: string): Promise<DirEntry[]>;
    export function remove(path: string, recursive?: boolean): Promise<void>;
}
