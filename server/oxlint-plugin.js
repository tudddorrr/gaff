// Rules this repo adds on top of oxlint's own.

// A function takes at most three parameters; a function that takes more than three takes one
// object parameter instead, and an object parameter stands alone.
const objectParams = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'A function takes at most three parameters, and an object parameter takes no other.',
    },
    schema: [],
  },
  create(context) {
    const check = (node) => {
      const params = node.params ?? []

      if (params.length > 3) {
        context.report({
          node,
          message: 'A function takes at most three parameters; take one object parameter instead.',
        })

        return
      }

      const object = params.find((param) => param.type === 'ObjectPattern')

      if (object !== undefined && params.length > 1) {
        context.report({
          node,
          message: 'An object parameter stands alone; take one object parameter or none.',
        })
      }
    }

    return {
      FunctionDeclaration: check,
      FunctionExpression: check,
      ArrowFunctionExpression: check,
    }
  },
}

export default {
  meta: { name: 'gaff' },
  rules: { 'object-params': objectParams },
}
