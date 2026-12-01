import Link from 'next/link';
import { ArrowRight, Boxes, ShieldCheck, Terminal } from 'lucide-react';

const features = [
  {
    icon: Terminal,
    title: 'One command surface',
    text: 'Homes, warps, spawn, teleport requests, economy, kits and moderation without installing eight separate plugins.',
  },
  {
    icon: ShieldCheck,
    title: 'Permissions that fit',
    text: 'LuckPerms-style groups, weights, parents, prefixes and wildcards, backed by the host permission event.',
  },
  {
    icon: Boxes,
    title: 'Small, inspectable storage',
    text: 'Plain JSON and TOML files with atomic writes. Easy to back up, copy and review.',
  },
];

export default function HomePage() {
  return (
    <main className="flex-1">
      <section className="mx-auto flex w-full max-w-5xl flex-col gap-8 px-6 py-20 lg:py-28">
        <div className="flex flex-col gap-5">
          <span className="w-fit rounded-full border px-3 py-1 text-xs font-medium text-fd-muted-foreground">
            Pumpkin plugin API 0.2.1 · WIT 0.1 · wasm32-wasip2
          </span>
          <h1 className="max-w-3xl text-4xl font-bold tracking-tight sm:text-6xl">
            The unified core for Pumpkin servers.
          </h1>
          <p className="max-w-2xl text-lg text-fd-muted-foreground">
            A single sandboxed Wasm plugin for essentials commands, economy, kits, moderation,
            chat, tab formatting and LuckPerms-style permissions. Built in Rust, designed to be
            audited and changed over time.
          </p>
          <div className="flex flex-wrap gap-3">
            <Link
              href="/docs/getting-started/installation"
              className="inline-flex items-center gap-2 rounded-lg bg-fd-primary px-4 py-2 text-sm font-medium text-fd-primary-foreground"
            >
              Install the plugin <ArrowRight className="size-4" />
            </Link>
            <Link
              href="/docs"
              className="inline-flex items-center gap-2 rounded-lg border px-4 py-2 text-sm font-medium"
            >
              Read the documentation
            </Link>
          </div>
        </div>

        <div className="grid gap-4 md:grid-cols-3">
          {features.map(({ icon: Icon, title, text }) => (
            <div key={title} className="rounded-xl border bg-fd-card p-5">
              <Icon className="mb-4 size-5 text-fd-primary" />
              <h2 className="mb-2 font-semibold">{title}</h2>
              <p className="text-sm leading-6 text-fd-muted-foreground">{text}</p>
            </div>
          ))}
        </div>

        <div className="rounded-xl border bg-fd-muted/40 p-5 text-sm text-fd-muted-foreground">
          <strong className="text-fd-foreground">Compatibility note:</strong> the published API is
          still moving. This plugin pins <code>pumpkin-plugin-api 0.2.1</code> and is tested against
          Pumpkin <code>0.2.2+26.3-26.60</code>. There is no plugin API 2.0 yet.
        </div>
      </section>
    </main>
  );
}
