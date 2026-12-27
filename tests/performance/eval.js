let checksum = 0;

for (let iteration = 0; iteration < 50; iteration++) {
    const values = Array.from({ length: 1000 }, (_, index) => index + iteration);
    checksum += values
        .filter((value) => value % 3 === 0)
        .map((value) => value * 7)
        .reduce((sum, value) => sum + value, 0);
}

if (checksum !== 61135662) {
    throw new Error(`unexpected eval checksum: ${checksum}`);
}
