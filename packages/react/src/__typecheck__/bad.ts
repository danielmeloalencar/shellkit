// Gate NEGATIVO de tipos (padrão do core): este arquivo tem erros deliberados
// e o typecheck:bad PRECISA falhar. Não corrigir nem incluir no tsconfig normal.
import { useWindows, useApps, WindowSurface } from "../index.ts";

export function errosDeliberados() {
  const windows = useWindows();
  // erro 1: focus espera string, não number
  windows.focus(123);
  // erro 2: setGeometry espera rect com width/height, não string
  windows.setGeometry("w1", "grande");
  const apps = useApps();
  // erro 3: launch espera o id do app (string), não o objeto inteiro
  apps.launch(apps.all);
  // erro 4: WindowSurface exige id
  return WindowSurface({});
}