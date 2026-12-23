import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter, Route, Routes } from "react-router-dom";
import { AppProviders } from "@/app/providers";
import { AuthProvider } from "@/auth/AuthProvider";
import { RequireAuth } from "@/auth/RequireAuth";
import { ToastProvider } from "@/components/feedback/Toaster";
import { TooltipProvider } from "@/components/ui/tooltip";
import { AppLayout } from "@/layout/AppLayout";
import { PublicLayout } from "@/layout/PublicLayout";
import { CallbackPage } from "@/pages/CallbackPage";
import { ChatPage } from "@/pages/ChatPage";
import { DrawPage } from "@/pages/DrawPage";
import { GoPage } from "@/pages/GoPage";
import { RustPage } from "@/pages/RustPage";
import { WelcomePage } from "@/pages/WelcomePage";
import { WsCommonPage } from "@/pages/WsCommonPage";
import { RealtimeProvider } from "@/realtime/react";
import { ThemeProvider } from "@/theme/ThemeProvider";
import "./styles.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ThemeProvider>
      <TooltipProvider delay={300}>
        <BrowserRouter>
          <AuthProvider>
            <AppProviders>
              <RealtimeProvider>
                <ToastProvider>
                  <Routes>
                    <Route element={<PublicLayout />}>
                      <Route index element={<WelcomePage />} />
                      <Route path="callback" element={<CallbackPage />} />
                      <Route path="*" element={<p className="text-sm text-muted-foreground">Такой страницы нет.</p>} />
                    </Route>
                    <Route element={<AppLayout />}>
                      <Route
                        path="go"
                        element={
                          <RequireAuth>
                            <GoPage />
                          </RequireAuth>
                        }
                      />
                      <Route
                        path="rust"
                        element={
                          <RequireAuth>
                            <RustPage />
                          </RequireAuth>
                        }
                      />
                      <Route
                        path="ws-common"
                        element={
                          <RequireAuth>
                            <WsCommonPage />
                          </RequireAuth>
                        }
                      />
                      <Route
                        path="chat"
                        element={
                          <RequireAuth>
                            <ChatPage />
                          </RequireAuth>
                        }
                      />
                      <Route
                        path="draw"
                        element={
                          <RequireAuth>
                            <DrawPage />
                          </RequireAuth>
                        }
                      />
                    </Route>
                  </Routes>
                </ToastProvider>
              </RealtimeProvider>
            </AppProviders>
          </AuthProvider>
        </BrowserRouter>
      </TooltipProvider>
    </ThemeProvider>
  </StrictMode>,
);
