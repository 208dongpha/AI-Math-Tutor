import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import "katex/dist/katex.min.css";
import "./styles.css";

const rootElement = document.getElementById("root");

if (rootElement === null) {
  throw new Error("Root element #root is missing from index.html");
}

ReactDOM.createRoot(rootElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
