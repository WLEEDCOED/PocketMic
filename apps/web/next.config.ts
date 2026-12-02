import type { NextConfig } from "next";
const config: NextConfig = {
  transpilePackages: ["@pocketmic/protocol"],
  poweredByHeader: false,
  devIndicators: false,
  async headers() {
    return [{ source: "/:path*", headers: [
      { key: "Referrer-Policy", value: "no-referrer" },
      { key: "X-Content-Type-Options", value: "nosniff" },
      { key: "X-Frame-Options", value: "DENY" },
      { key: "Permissions-Policy", value: "microphone=(), camera=(), geolocation=()" },
      { key: "Strict-Transport-Security", value: "max-age=31536000" },
    ] }, { source: "/connect", headers: [
      { key: "Permissions-Policy", value: "microphone=(self), camera=(), geolocation=(), screen-wake-lock=(self)" },
      { key: "Cache-Control", value: "private, no-store, max-age=0" },
      { key: "X-Robots-Tag", value: "noindex, nofollow" },
    ] }, { source: "/api/:path*", headers: [
      { key: "Cache-Control", value: "private, no-store, max-age=0" },
    ] }];
  },
};
export default config;
