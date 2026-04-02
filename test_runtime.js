// Test runtime APIs
console.log("Testing runtime APIs...\n");

// Test Date.now
console.log("Date.now():", Date.now());

// Test process object
console.log("\nprocess object:");
console.log("  version:", process.version);
console.log("  platform:", process.platform);
console.log("  arch:", process.arch);
console.log("  cwd:", process.cwd());

console.log("\nprocess.env (sample):");
console.log("  CARGO:", process.env.CARGO);
console.log("  RUSTUP_HOME:", process.env.RUSTUP_HOME);
console.log("  USER:", process.env.USER);

console.log("\nAll tests passed!");
