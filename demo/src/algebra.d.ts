declare module "virtual:algraf-algebra" {
  export interface Chapter {
    id: string;
    title: string;
    before: string;
    after: string;
    files: Record<string, string>;
    examples: { label: string; source: string }[];
  }
  const chapters: Chapter[];
  export default chapters;
}
