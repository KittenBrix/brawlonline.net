// controller_layout.ts - what app.tsx reads as controller mode in the phone apps (README.md beside this file): its bar
// under the page only while a controller is there (use_controller_layout.ts). Everyone else reads upstream's store.
import { useControllerLayout } from "@/lib/controller/use_controller_layout";

export const useControllerMode = (_on: unknown): boolean => useControllerLayout();
