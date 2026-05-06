export function filestampLocal(now = new Date()): string {
    const pad2 = (value: number) => value.toString().padStart(2, '0');
    const year = now.getFullYear();
    const month = pad2(now.getMonth() + 1);
    const day = pad2(now.getDate());
    const hour = pad2(now.getHours());
    const minute = pad2(now.getMinutes());
    const second = pad2(now.getSeconds());
    return `${year}${month}${day}-${hour}${minute}${second}`;
}
