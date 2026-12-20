import type {TabularisClient} from '@/api/client';
import type {RegistryPluginWithStatus} from '@/types/plugins';

const REGISTRY_CACHE_TTL_MS = 15 * 60 * 1000;

interface RegistryRequest {
    force: boolean;
    promise: Promise<RegistryPluginWithStatus[]>;
}

interface RegistryCache {
    data?: RegistryPluginWithStatus[];
    fetchedAt?: number;
    request?: RegistryRequest;
    generation: number;
}

const caches = new WeakMap<TabularisClient, Map<string, RegistryCache>>();

function cacheFor(client: TabularisClient, registryUrl: string | undefined) {
    const key = registryUrl ?? 'default';
    let byRegistry = caches.get(client);
    if (!byRegistry) {
        byRegistry = new Map();
        caches.set(client, byRegistry);
    }
    let cache = byRegistry.get(key);
    if (!cache) {
        cache = {generation: 0};
        byRegistry.set(key, cache);
    }
    return cache;
}

export function getCachedPluginRegistry(
    client: TabularisClient,
    registryUrl: string | undefined,
): RegistryPluginWithStatus[] | undefined {
    const cache = cacheFor(client, registryUrl);
    if (
        cache.data === undefined ||
        cache.fetchedAt === undefined ||
        Date.now() - cache.fetchedAt >= REGISTRY_CACHE_TTL_MS
    ) {
        return undefined;
    }
    return cache.data;
}

/** Reuse recent results and in-flight requests unless a caller explicitly refreshes. */
export function fetchPluginRegistry(
    client: TabularisClient,
    registryUrl: string | undefined,
    force = false,
): Promise<RegistryPluginWithStatus[]> {
    const cache = cacheFor(client, registryUrl);
    const cached = getCachedPluginRegistry(client, registryUrl);
    if (!force && cached !== undefined) return Promise.resolve(cached);
    if (cache.request && (!force || cache.request.force)) return cache.request.promise;

    const generation = ++cache.generation;
    const promise = client
        .call('fetch_plugin_registry', force ? {force: true} : undefined)
        .then((data) => {
            if (cache.generation === generation) {
                cache.data = data;
                cache.fetchedAt = Date.now();
            }
            return data;
        })
        .finally(() => {
            if (cache.request?.promise === promise) cache.request = undefined;
        });
    cache.request = {force, promise};
    return promise;
}

/** Clear a cached registry snapshot, primarily for isolated tests and host changes. */
export function invalidatePluginRegistryCache(
    client: TabularisClient,
    registryUrl: string | undefined,
): void {
    const cache = cacheFor(client, registryUrl);
    cache.generation += 1;
    cache.data = undefined;
    cache.fetchedAt = undefined;
    cache.request = undefined;
}
