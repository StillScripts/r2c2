declare namespace Cloudflare {
  interface Env {
    PIPELINE_SECRET?: string
  }
  interface GlobalProps {
    mainModule: typeof import("./index")
  }
}
