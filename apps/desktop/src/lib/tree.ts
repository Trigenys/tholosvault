// Arborescence d'affichage construite depuis la table des fichiers (chemins `/`).
import type { EntryRow } from "./api";

export interface TreeNode {
  name: string;
  /** Chemin complet depuis la racine de l'archive. */
  path: string;
  /** Présent pour un fichier, absent pour un dossier. */
  entry?: EntryRow;
  children: TreeNode[];
  /** Somme des tailles des fichiers contenus. */
  size: number;
  /** Nombre de fichiers contenus (1 pour un fichier). */
  files: number;
}

/** Dossiers d'abord, puis ordre alphabétique français. */
function sortNodes(nodes: TreeNode[]): void {
  nodes.sort((a, b) => {
    const dirA = a.entry ? 1 : 0;
    const dirB = b.entry ? 1 : 0;
    return dirA - dirB || a.name.localeCompare(b.name, "fr");
  });
  for (const n of nodes) sortNodes(n.children);
}

export function buildTree(entries: EntryRow[]): TreeNode[] {
  const root: TreeNode = { name: "", path: "", children: [], size: 0, files: 0 };
  for (const entry of entries) {
    const parts = entry.path.split("/").filter((p) => p.length > 0);
    let node = root;
    node.size += entry.size;
    node.files += 1;
    parts.forEach((part, i) => {
      const path = parts.slice(0, i + 1).join("/");
      const isFile = i === parts.length - 1;
      let child = node.children.find((c) => c.name === part && !c.entry === !isFile);
      if (!child) {
        child = { name: part, path, children: [], size: 0, files: 0 };
        if (isFile) child.entry = entry;
        node.children.push(child);
      }
      child.size += entry.size;
      child.files += 1;
      node = child;
    });
  }
  sortNodes(root.children);
  return root.children;
}
