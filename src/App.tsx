import { I18nProvider } from "./i18n/I18nContext";
import { HomePage } from "./pages/HomePage";

export function App() {
  return (
    <I18nProvider>
      <HomePage />
    </I18nProvider>
  );
}

export default App;
