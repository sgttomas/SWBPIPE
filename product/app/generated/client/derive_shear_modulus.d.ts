// Why: Verify the exact declaration by SHA-256 afae36b5182bc042f2913dd03caf1441b4e7b4622a43c8781e7641f4155a61f5
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "derive_shear_modulus": {"arguments": {"elastic_modulus": "number","poisson_ratio": "number","unit": "text"},"description": "Calculate the isotropic shear modulus in pascals from an elastic modulus and Poisson ratio.","layers": ["window","assistant"]};
  }
}
