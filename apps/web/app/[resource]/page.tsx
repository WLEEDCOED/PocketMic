import { notFound } from "next/navigation";
import { Resource } from '../../components/resource';
import { content, type ResourceKey } from '../../lib/content';

const keys = Object.keys(content);
export async function generateMetadata({ params }: { params: Promise<{ resource: string }> }) {
  const { resource } = await params;
  if (!keys.includes(resource)) return {};
  return { title: content[resource as ResourceKey].title[0] };
}
export default async function Page({ params }: { params: Promise<{ resource: string }> }) {
  const { resource } = await params;
  if (!keys.includes(resource)) notFound();
  return <Resource resource={resource as ResourceKey} />;
}
