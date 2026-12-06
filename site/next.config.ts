import type { NextConfig } from "next";

const REPO = "https://github.com/xevrion/gyotaku";

const nextConfig: NextConfig = {
  // Lets two local builds (say, a review build and a Lighthouse run) live
  // side by side without overwriting each other.
  distDir: process.env.NEXT_DIST_DIR ?? ".next",
  // The install commands use the site's own address, short enough to read
  // and type. The scripts are served from main, so they never drift from
  // the repo.
  async rewrites() {
    return [
      {
        source: "/install.sh",
        destination: "https://raw.githubusercontent.com/xevrion/gyotaku/main/install.sh",
      },
      {
        source: "/install.ps1",
        destination: "https://raw.githubusercontent.com/xevrion/gyotaku/main/install.ps1",
      },
    ];
  },
  // Release files are redirected rather than passed through, so large
  // downloads come straight from GitHub.
  async redirects() {
    return [
      {
        source: "/download/:file",
        destination: `${REPO}/releases/latest/download/:file`,
        permanent: false,
      },
      {
        source: "/download",
        destination: `${REPO}/releases/latest`,
        permanent: false,
      },
    ];
  },
};

export default nextConfig;
