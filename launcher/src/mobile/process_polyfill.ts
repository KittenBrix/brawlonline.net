// process_polyfill.ts - a `process` for the shared modules that read it at run time (process.env lookups the
// bundle's DefinePlugin does not replace). Imported first by entry.ts. `process.env.IOS_LAUNCHER` is a build-time
// literal both webpack.config.android.ts and webpack.config.ios.ts define (one "1", the other ""), so this file
// never touches a real `process` that doesn't exist yet in the page.
const w = window as any;
if (!w.process) {
  const platform = process.env.IOS_LAUNCHER ? "ios" : "android";
  w.process = { env: {}, platform, type: "renderer", versions: {}, arch: "arm64", pid: 1, cwd: () => "/" };
}
export {};
