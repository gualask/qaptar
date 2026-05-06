export function splitPathForDisplay(
    fullPath: string | null | undefined,
    fallbackName: string,
): { name: string; parent: string } {
    const trimmed = (fullPath ?? '').trim();
    if (!trimmed) {
        return { name: fallbackName, parent: '' };
    }

    const normalized = trimmed.replace(/\\/g, '/').replace(/\/+$/, '');
    if (!normalized) {
        return { name: fallbackName, parent: '' };
    }

    const separatorIndex = normalized.lastIndexOf('/');
    if (separatorIndex < 0) {
        return { name: normalized, parent: '' };
    }

    const name = normalized.slice(separatorIndex + 1) || normalized;
    const parent = normalized.slice(0, separatorIndex);
    return {
        name,
        parent: parent || '/',
    };
}
