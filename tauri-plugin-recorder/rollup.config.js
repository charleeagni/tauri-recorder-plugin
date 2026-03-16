import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { cwd } from 'node:process'
import typescript from '@rollup/plugin-typescript'

const pkg = JSON.parse(readFileSync(join(cwd(), 'package.json'), 'utf8'))

const external = [
  /^@tauri-apps\/api/,
  /^react/,
  ...Object.keys(pkg.dependencies || {}),
  ...Object.keys(pkg.peerDependencies || {})
]

const tsPlugin = typescript({
  declaration: true,
  declarationDir: 'dist-js'
})

export default [
  {
    input: 'guest-js/index.ts',
    output: [
      { file: 'dist-js/index.js', format: 'esm' },
      { file: 'dist-js/index.cjs', format: 'cjs' }
    ],
    plugins: [tsPlugin],
    external
  },
  {
    input: 'guest-js/react.tsx',
    output: [
      { file: 'dist-js/react.js', format: 'esm' },
      { file: 'dist-js/react.cjs', format: 'cjs' }
    ],
    plugins: [tsPlugin],
    external
  }
]
