import type { Metadata, Viewport } from "next";
import { Connect } from "../../components/connect";
export const metadata: Metadata = { title: "Connect phone", robots: { index: false, follow: false } };
export const viewport: Viewport = { width: "device-width", initialScale: 1, viewportFit: "cover", themeColor: "#0c1017" };
export default function Page() { return <Connect />; }
