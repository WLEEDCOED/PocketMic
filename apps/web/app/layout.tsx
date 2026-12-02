import type { Metadata } from "next";
import { headers } from "next/headers";
import { Shell } from "../components/shell";
import "./style.css";

export const metadata: Metadata = {
  title: { default: "PocketMic · Your phone. Your microphone.", template: "%s · PocketMic" },
  description: "Use an iPhone or Android phone as a wireless microphone for Windows.",
  icons: ["/brand.svg"],
};

export default async function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  await headers();
  return <html lang="en" suppressHydrationWarning><body><Shell>{children}</Shell></body></html>;
}
