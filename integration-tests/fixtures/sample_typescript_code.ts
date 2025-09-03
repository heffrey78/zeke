//@@INTERFACE:ComponentMetadata:v1.0.0@@
interface ComponentMetadata {
    id: string;
    name: string;
    version: string;
    capabilities: string[];
    dependencies: string[];
}
//@@END:ComponentMetadata@@

//@@CLASS:VectorDatabase:v1.0.0@@
export class VectorDatabase {
    private client: any;
    private collections: Map<string, any> = new Map();

    constructor(connectionUrl: string) {
        this.client = this.initializeClient(connectionUrl);
    }

    private initializeClient(url: string) {
        // Mock client initialization
        return { url };
    }

    async createCollection(name: string, vectorSize: number): Promise<void> {
        this.collections.set(name, {
            name,
            vectorSize,
            points: []
        });
    }

    async insertVector(
        collection: string,
        id: string,
        vector: number[],
        metadata: Record<string, any>
    ): Promise<void> {
        const coll = this.collections.get(collection);
        if (!coll) {
            throw new Error(`Collection ${collection} not found`);
        }

        coll.points.push({ id, vector, metadata });
    }

    async searchSimilar(
        collection: string,
        queryVector: number[],
        limit: number = 10
    ): Promise<SearchResult[]> {
        const coll = this.collections.get(collection);
        if (!coll) {
            throw new Error(`Collection ${collection} not found`);
        }

        return coll.points
            .map((point: any) => ({
                id: point.id,
                score: this.calculateSimilarity(queryVector, point.vector),
                metadata: point.metadata
            }))
            .sort((a: any, b: any) => b.score - a.score)
            .slice(0, limit);
    }

    private calculateSimilarity(a: number[], b: number[]): number {
        if (a.length !== b.length) return 0;
        
        const dotProduct = a.reduce((sum, val, i) => sum + val * b[i], 0);
        const normA = Math.sqrt(a.reduce((sum, val) => sum + val * val, 0));
        const normB = Math.sqrt(b.reduce((sum, val) => sum + val * val, 0));
        
        return normA === 0 || normB === 0 ? 0 : dotProduct / (normA * normB);
    }
}
//@@END:VectorDatabase@@

//@@INTERFACE:SearchResult:v1.0.0@@
interface SearchResult {
    id: string;
    score: number;
    metadata: Record<string, any>;
}
//@@END:SearchResult@@

//@@FUNCTION:parseComponentDefinition:v1.0.0@@
export function parseComponentDefinition(code: string): ComponentMetadata | null {
    const lines = code.split('\n');
    let inComponent = false;
    let componentData: Partial<ComponentMetadata> = {};

    for (const line of lines) {
        const trimmed = line.trim();
        
        if (trimmed.startsWith('//@@') && trimmed.includes(':')) {
            const match = trimmed.match(/\/\/@@(\w+):([^:]+):v([\d.]+)@@/);
            if (match) {
                componentData.name = match[2];
                componentData.version = `v${match[3]}`;
                inComponent = true;
            }
        } else if (trimmed.startsWith('//@@END:')) {
            inComponent = false;
        }
    }

    if (componentData.name && componentData.version) {
        return {
            id: generateId(),
            name: componentData.name,
            version: componentData.version,
            capabilities: extractCapabilities(code),
            dependencies: extractDependencies(code)
        };
    }

    return null;
}
//@@END:parseComponentDefinition@@

//@@FUNCTION:generateId:v1.0.0@@
function generateId(): string {
    return Math.random().toString(36).substr(2, 9);
}
//@@END:generateId@@

//@@FUNCTION:extractCapabilities:v1.0.0@@
function extractCapabilities(code: string): string[] {
    const capabilities: string[] = [];
    const keywords = ['calculate', 'search', 'parse', 'create', 'update', 'delete'];
    
    for (const keyword of keywords) {
        if (code.toLowerCase().includes(keyword)) {
            capabilities.push(keyword);
        }
    }
    
    return capabilities;
}
//@@END:extractCapabilities@@

//@@FUNCTION:extractDependencies:v1.0.0@@
function extractDependencies(code: string): string[] {
    const dependencies: string[] = [];
    const importRegex = /import\s+.*?\s+from\s+['"]([^'"]+)['"]/g;
    
    let match;
    while ((match = importRegex.exec(code)) !== null) {
        dependencies.push(match[1]);
    }
    
    return dependencies;
}
//@@END:extractDependencies@@