import { Inter } from 'next/font/google';
import type { Metadata } from 'next';
import { Provider } from '@/components/provider';
import { siteUrl } from '@/lib/shared';
import './global.css';

const inter = Inter({ subsets: ['latin'] });

export const metadata: Metadata = {
  metadataBase: new URL(siteUrl),
  title: {
    default: 'Pumpkin Unified Core',
    template: '%s | Pumpkin Unified Core',
  },
  description:
    'One Wasm plugin for Pumpkin that unifies EssentialsX-style commands, economy, kits, moderation, chat, tab formatting and LuckPerms-style permissions.',
  applicationName: 'Pumpkin Unified Core',
  keywords: ['Pumpkin', 'Minecraft', 'Rust', 'Wasm', 'EssentialsX', 'LuckPerms', 'CMI'],
  openGraph: {
    type: 'website',
    siteName: 'Pumpkin Unified Core',
    url: siteUrl,
  },
};

export default function Layout({ children }: LayoutProps<'/'>) {
  return (
    <html lang="en" className={inter.className} suppressHydrationWarning>
      <body className="flex flex-col min-h-screen">
        <Provider>{children}</Provider>
      </body>
    </html>
  );
}
