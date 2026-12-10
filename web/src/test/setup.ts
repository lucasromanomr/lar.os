// Shared test setup: unmount rendered components after each test (Testing Library does this
// automatically only with Vitest globals, which this project keeps off).
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(() => cleanup());
