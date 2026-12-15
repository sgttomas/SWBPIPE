//! Deterministic unit catalog and conversion primitives.
//!
//! This crate implements the Phase B1 unit catalog accepted by DEC-018:
//! SI-canonical calculations, a closed dual SI/US display catalog,
//! reviewed public definitional conversion constants, explicit absolute vs
//! interval temperature semantics, and explicit gauge vs absolute pressure
//! semantics. It does not encode protected standards data, user project data,
//! rule-pack values, material allowables, or professional approval.

use std::error::Error;
use std::fmt;

pub const INCH_IN_METERS: f64 = 0.0254;
pub const FOOT_IN_METERS: f64 = 0.3048;
pub const POUND_MASS_IN_KILOGRAMS: f64 = 0.453_592_37;
pub const STANDARD_GRAVITY_M_PER_S2: f64 = 9.806_65;
pub const POUND_FORCE_IN_NEWTONS: f64 = 4.448_221_615_260_5;
pub const SQUARE_INCH_IN_SQUARE_METERS: f64 = 0.000_645_16;
pub const PSI_IN_PASCALS: f64 = POUND_FORCE_IN_NEWTONS / SQUARE_INCH_IN_SQUARE_METERS;
pub const KSI_IN_PASCALS: f64 = 1_000.0 * PSI_IN_PASCALS;
pub const STANDARD_ATMOSPHERE_IN_PASCALS: f64 = 101_325.0;
pub const CELSIUS_ABSOLUTE_ZERO_OFFSET_K: f64 = 273.15;
pub const FAHRENHEIT_ABSOLUTE_ZERO_OFFSET_R: f64 = 459.67;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dimension {
    Dimensionless,
    Length,
    Mass,
    Time,
    Temperature,
    TemperatureInterval,
    Angle,
    Rotation,
    Force,
    ForcePerLength,
    Moment,
    Pressure,
    Stress,
    Area,
    Volume,
    Density,
    LinearStiffness,
    RotationalStiffness,
    Displacement,
    Velocity,
    Acceleration,
    ThermalConductivity,
    SpecificHeat,
    ThermalExpansionCoefficient,
    SecondMomentArea,
    SectionModulus,
    MassPerLength,
    VolumePerLength,
    Slope,
    Frequency,
    AngularFrequency,
    RotationPerLength,
    LengthPerRotation,
    RotationalGeneralizedMass,
    MassLengthPerRotation,
    TimeSquared,
    Tbd,
}

pub const DIMENSIONS: &[Dimension] = &[
    Dimension::Dimensionless,
    Dimension::Length,
    Dimension::Mass,
    Dimension::Time,
    Dimension::Temperature,
    Dimension::TemperatureInterval,
    Dimension::Angle,
    Dimension::Rotation,
    Dimension::Force,
    Dimension::ForcePerLength,
    Dimension::Moment,
    Dimension::Pressure,
    Dimension::Stress,
    Dimension::Area,
    Dimension::Volume,
    Dimension::Density,
    Dimension::LinearStiffness,
    Dimension::RotationalStiffness,
    Dimension::Displacement,
    Dimension::Velocity,
    Dimension::Acceleration,
    Dimension::ThermalConductivity,
    Dimension::SpecificHeat,
    Dimension::ThermalExpansionCoefficient,
    Dimension::SecondMomentArea,
    Dimension::SectionModulus,
    Dimension::MassPerLength,
    Dimension::VolumePerLength,
    Dimension::Slope,
    Dimension::Frequency,
    Dimension::AngularFrequency,
    Dimension::RotationPerLength,
    Dimension::LengthPerRotation,
    Dimension::RotationalGeneralizedMass,
    Dimension::MassLengthPerRotation,
    Dimension::TimeSquared,
    Dimension::Tbd,
];

impl Dimension {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dimensionless => "dimensionless",
            Self::Length => "length",
            Self::Mass => "mass",
            Self::Time => "time",
            Self::Temperature => "temperature",
            Self::TemperatureInterval => "temperature_interval",
            Self::Angle => "angle",
            Self::Rotation => "rotation",
            Self::Force => "force",
            Self::ForcePerLength => "force_per_length",
            Self::Moment => "moment",
            Self::Pressure => "pressure",
            Self::Stress => "stress",
            Self::Area => "area",
            Self::Volume => "volume",
            Self::Density => "density",
            Self::LinearStiffness => "linear_stiffness",
            Self::RotationalStiffness => "rotational_stiffness",
            Self::Displacement => "displacement",
            Self::Velocity => "velocity",
            Self::Acceleration => "acceleration",
            Self::ThermalConductivity => "thermal_conductivity",
            Self::SpecificHeat => "specific_heat",
            Self::ThermalExpansionCoefficient => "thermal_expansion_coefficient",
            Self::SecondMomentArea => "second_moment_area",
            Self::SectionModulus => "section_modulus",
            Self::MassPerLength => "mass_per_length",
            Self::VolumePerLength => "volume_per_length",
            Self::Slope => "slope",
            Self::Frequency => "frequency",
            Self::AngularFrequency => "angular_frequency",
            Self::RotationPerLength => "rotation_per_length",
            Self::LengthPerRotation => "length_per_rotation",
            Self::RotationalGeneralizedMass => "rotational_generalized_mass",
            Self::MassLengthPerRotation => "mass_length_per_rotation",
            Self::TimeSquared => "time_squared",
            Self::Tbd => "TBD",
        }
    }

    pub fn from_schema_value(value: &str) -> Result<Self, UnitError> {
        match value {
            "dimensionless" => Ok(Self::Dimensionless),
            "length" => Ok(Self::Length),
            "mass" => Ok(Self::Mass),
            "time" => Ok(Self::Time),
            "temperature" => Ok(Self::Temperature),
            "temperature_interval" => Ok(Self::TemperatureInterval),
            "angle" => Ok(Self::Angle),
            "rotation" => Ok(Self::Rotation),
            "force" => Ok(Self::Force),
            "force_per_length" => Ok(Self::ForcePerLength),
            "moment" => Ok(Self::Moment),
            "pressure" => Ok(Self::Pressure),
            "stress" => Ok(Self::Stress),
            "area" => Ok(Self::Area),
            "volume" => Ok(Self::Volume),
            "density" => Ok(Self::Density),
            "linear_stiffness" => Ok(Self::LinearStiffness),
            "rotational_stiffness" => Ok(Self::RotationalStiffness),
            "displacement" => Ok(Self::Displacement),
            "velocity" => Ok(Self::Velocity),
            "acceleration" => Ok(Self::Acceleration),
            "thermal_conductivity" => Ok(Self::ThermalConductivity),
            "specific_heat" => Ok(Self::SpecificHeat),
            "thermal_expansion_coefficient" => Ok(Self::ThermalExpansionCoefficient),
            "second_moment_area" => Ok(Self::SecondMomentArea),
            "section_modulus" => Ok(Self::SectionModulus),
            "mass_per_length" => Ok(Self::MassPerLength),
            "volume_per_length" => Ok(Self::VolumePerLength),
            "slope" => Ok(Self::Slope),
            "frequency" => Ok(Self::Frequency),
            "angular_frequency" => Ok(Self::AngularFrequency),
            "rotation_per_length" => Ok(Self::RotationPerLength),
            "length_per_rotation" => Ok(Self::LengthPerRotation),
            "rotational_generalized_mass" => Ok(Self::RotationalGeneralizedMass),
            "mass_length_per_rotation" => Ok(Self::MassLengthPerRotation),
            "time_squared" => Ok(Self::TimeSquared),
            "TBD" => Ok(Self::Tbd),
            "temperature_difference" => Err(UnitError::RetiredDimensionAlias {
                alias: "temperature_difference",
                replacement: "temperature_interval",
            }),
            "area_moment" => Err(UnitError::RetiredDimensionAlias {
                alias: "area_moment",
                replacement: "second_moment_area",
            }),
            _ => Err(UnitError::UnknownDimension(value.to_string())),
        }
    }

    pub fn vector(self) -> DimensionVector {
        match self {
            Self::Dimensionless | Self::Slope => DimensionVector::ZERO,
            Self::Length | Self::Displacement => DimensionVector::new(1, 0, 0, 0, 0),
            Self::Mass => DimensionVector::new(0, 1, 0, 0, 0),
            Self::Time => DimensionVector::new(0, 0, 1, 0, 0),
            Self::Temperature | Self::TemperatureInterval => DimensionVector::new(0, 0, 0, 1, 0),
            Self::Angle | Self::Rotation => DimensionVector::new(0, 0, 0, 0, 1),
            Self::Force => DimensionVector::new(1, 1, -2, 0, 0),
            Self::ForcePerLength => DimensionVector::new(0, 1, -2, 0, 0),
            Self::Moment => DimensionVector::new(2, 1, -2, 0, 0),
            Self::Pressure | Self::Stress => DimensionVector::new(-1, 1, -2, 0, 0),
            Self::Area => DimensionVector::new(2, 0, 0, 0, 0),
            Self::Volume => DimensionVector::new(3, 0, 0, 0, 0),
            Self::Density => DimensionVector::new(-3, 1, 0, 0, 0),
            Self::LinearStiffness => DimensionVector::new(0, 1, -2, 0, 0),
            Self::RotationalStiffness => DimensionVector::new(2, 1, -2, 0, -1),
            Self::Velocity => DimensionVector::new(1, 0, -1, 0, 0),
            Self::Acceleration => DimensionVector::new(1, 0, -2, 0, 0),
            Self::ThermalConductivity => DimensionVector::new(1, 1, -3, -1, 0),
            Self::SpecificHeat => DimensionVector::new(2, 0, -2, -1, 0),
            Self::ThermalExpansionCoefficient => DimensionVector::new(0, 0, 0, -1, 0),
            Self::SecondMomentArea => DimensionVector::new(4, 0, 0, 0, 0),
            Self::SectionModulus => DimensionVector::new(3, 0, 0, 0, 0),
            Self::MassPerLength => DimensionVector::new(-1, 1, 0, 0, 0),
            Self::VolumePerLength => DimensionVector::new(2, 0, 0, 0, 0),
            // Model document 0.9.0's dynamics set (DEL-02-01 Design `model-document-0.9.0.md`
            // §2.4): separate named dimensions, checked by name, never matched by vector.
            Self::Frequency => DimensionVector::new(0, 0, -1, 0, 0),
            Self::AngularFrequency => DimensionVector::new(0, 0, -1, 0, 1),
            Self::RotationPerLength => DimensionVector::new(-1, 0, 0, 0, 1),
            Self::LengthPerRotation => DimensionVector::new(1, 0, 0, 0, -1),
            Self::RotationalGeneralizedMass => DimensionVector::new(2, 1, 0, 0, -2),
            // The translation–rotation coupling of a mass matrix whose rotations are in
            // radians (DEL-04-09 Design `modal-analysis.md` §5.3.5; the D-01 engineering
            // extension of 2026-11-04): a named dimension, checked by name, never matched by vector.
            Self::MassLengthPerRotation => DimensionVector::new(1, 1, 0, 0, -1),
            // The diagonally scaled mass D·M·D, D = diag(k_ii^-½), of a modal pencil (DEL-04-09
            // Design `modal-analysis.md` §5.3.5; the D-01 engineering extension of 2026-11-04):
            // a named dimension, checked by name, never matched by vector.
            Self::TimeSquared => DimensionVector::new(0, 0, 2, 0, 0),
            Self::Tbd => DimensionVector::TBD,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimensionVector {
    pub length: i8,
    pub mass: i8,
    pub time: i8,
    pub temperature: i8,
    pub angle: i8,
    pub unresolved: bool,
}

impl DimensionVector {
    pub const ZERO: Self = Self::new(0, 0, 0, 0, 0);
    pub const TBD: Self = Self {
        length: 0,
        mass: 0,
        time: 0,
        temperature: 0,
        angle: 0,
        unresolved: true,
    };

    pub const fn new(length: i8, mass: i8, time: i8, temperature: i8, angle: i8) -> Self {
        Self {
            length,
            mass,
            time,
            temperature,
            angle,
            unresolved: false,
        }
    }

    pub fn multiply(self, other: Self) -> Result<Self, UnitError> {
        self.combine(other, 1)
    }

    pub fn divide(self, other: Self) -> Result<Self, UnitError> {
        self.combine(other, -1)
    }

    pub fn powi(self, exponent: i8) -> Result<Self, UnitError> {
        if self.unresolved {
            return Err(UnitError::UnresolvedDimension);
        }
        Ok(Self::new(
            self.length * exponent,
            self.mass * exponent,
            self.time * exponent,
            self.temperature * exponent,
            self.angle * exponent,
        ))
    }

    fn combine(self, other: Self, sign: i8) -> Result<Self, UnitError> {
        if self.unresolved || other.unresolved {
            return Err(UnitError::UnresolvedDimension);
        }
        Ok(Self::new(
            self.length + sign * other.length,
            self.mass + sign * other.mass,
            self.time + sign * other.time,
            self.temperature + sign * other.temperature,
            self.angle + sign * other.angle,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnitId {
    KilonewtonPerMeter,
    Kilonewton,
    KilonewtonMeter,
    Gigapascal,
    Bar,
    NewtonPerMillimeter,
    KilonewtonPerMillimeter,
    PerDegreeFahrenheit,

    One,
    Meter,
    Millimeter,
    Inch,
    Foot,
    Kilogram,
    PoundMass,
    Second,
    Kelvin,
    DegreeCelsius,
    DegreeFahrenheit,
    DegreeRankine,
    KelvinInterval,
    DegreeCelsiusInterval,
    DegreeFahrenheitInterval,
    DegreeRankineInterval,
    Radian,
    Degree,
    Newton,
    PoundForce,
    NewtonPerMeter,
    PoundForcePerFoot,
    PoundForcePerInch,
    NewtonMeter,
    PoundForceInch,
    PoundForceFoot,
    Pascal,
    Kilopascal,
    Megapascal,
    Psi,
    Ksi,
    SquareMeter,
    SquareMillimeter,
    SquareInch,
    CubicMeter,
    CubicInch,
    KilogramPerCubicMeter,
    PoundMassPerCubicInch,
    NewtonPerMeterLinear,
    NewtonMeterPerRadian,
    MeterPerSecond,
    MeterPerSecondSquared,
    WattPerMeterKelvin,
    JoulePerKilogramKelvin,
    PerKelvin,
    PerDegreeCelsius,
    MeterFourth,
    MillimeterFourth,
    InchFourth,
    MeterCubed,
    MillimeterCubed,
    InchCubed,
    KilogramPerMeter,
    PoundMassPerFoot,
    SquareMeterPerMeter,
    Hertz,
    RadianPerSecond,
    RadianPerMeter,
    RadianPerMillimeter,
    RadianPerInch,
    MeterPerRadian,
    MillimeterPerRadian,
    InchPerRadian,
    KilogramSquareMeterPerSquareRadian,
    PoundMassSquareInchPerSquareRadian,
    PoundMassSquareFootPerSquareRadian,
    KilogramMeterPerRadian,
    PoundMassInchPerRadian,
    PoundMassFootPerRadian,
    SquareSecond,
}

impl UnitId {
    pub fn catalog_id(self) -> &'static str {
        match self {
            Self::KilonewtonPerMeter => "unit:kilonewton_per_meter",
            Self::Kilonewton => "unit:kilonewton",
            Self::KilonewtonMeter => "unit:kilonewton_meter",
            Self::Gigapascal => "unit:gigapascal",
            Self::Bar => "unit:bar",
            Self::NewtonPerMillimeter => "unit:newton_per_millimeter",
            Self::KilonewtonPerMillimeter => "unit:kilonewton_per_millimeter",
            Self::PerDegreeFahrenheit => "unit:per_degree_fahrenheit",
            Self::One => "unit:one",
            Self::Meter => "unit:meter",
            Self::Millimeter => "unit:millimeter",
            Self::Inch => "unit:inch",
            Self::Foot => "unit:foot",
            Self::Kilogram => "unit:kilogram",
            Self::PoundMass => "unit:pound_mass",
            Self::Second => "unit:second",
            Self::Kelvin => "unit:kelvin",
            Self::DegreeCelsius => "unit:degree_celsius",
            Self::DegreeFahrenheit => "unit:degree_fahrenheit",
            Self::DegreeRankine => "unit:degree_rankine",
            Self::KelvinInterval => "unit:kelvin_interval",
            Self::DegreeCelsiusInterval => "unit:degree_celsius_interval",
            Self::DegreeFahrenheitInterval => "unit:degree_fahrenheit_interval",
            Self::DegreeRankineInterval => "unit:degree_rankine_interval",
            Self::Radian => "unit:radian",
            Self::Degree => "unit:degree",
            Self::Newton => "unit:newton",
            Self::PoundForce => "unit:pound_force",
            Self::NewtonPerMeter => "unit:newton_per_meter",
            Self::PoundForcePerFoot => "unit:pound_force_per_foot",
            Self::PoundForcePerInch => "unit:pound_force_per_inch",
            Self::NewtonMeter => "unit:newton_meter",
            Self::PoundForceInch => "unit:pound_force_inch",
            Self::PoundForceFoot => "unit:pound_force_foot",
            Self::Pascal => "unit:pascal",
            Self::Kilopascal => "unit:kilopascal",
            Self::Megapascal => "unit:megapascal",
            Self::Psi => "unit:psi",
            Self::Ksi => "unit:ksi",
            Self::SquareMeter => "unit:square_meter",
            Self::SquareMillimeter => "unit:square_millimeter",
            Self::SquareInch => "unit:square_inch",
            Self::CubicMeter => "unit:cubic_meter",
            Self::CubicInch => "unit:cubic_inch",
            Self::KilogramPerCubicMeter => "unit:kilogram_per_cubic_meter",
            Self::PoundMassPerCubicInch => "unit:pound_mass_per_cubic_inch",
            Self::NewtonPerMeterLinear => "unit:newton_per_meter_linear",
            Self::NewtonMeterPerRadian => "unit:newton_meter_per_radian",
            Self::MeterPerSecond => "unit:meter_per_second",
            Self::MeterPerSecondSquared => "unit:meter_per_second_squared",
            Self::WattPerMeterKelvin => "unit:watt_per_meter_kelvin",
            Self::JoulePerKilogramKelvin => "unit:joule_per_kilogram_kelvin",
            Self::PerKelvin => "unit:per_kelvin",
            Self::PerDegreeCelsius => "unit:per_degree_celsius",
            Self::MeterFourth => "unit:meter_fourth",
            Self::MillimeterFourth => "unit:millimeter_fourth",
            Self::InchFourth => "unit:inch_fourth",
            Self::MeterCubed => "unit:meter_cubed",
            Self::MillimeterCubed => "unit:millimeter_cubed",
            Self::InchCubed => "unit:inch_cubed",
            Self::KilogramPerMeter => "unit:kilogram_per_meter",
            Self::PoundMassPerFoot => "unit:pound_mass_per_foot",
            Self::SquareMeterPerMeter => "unit:square_meter_per_meter",
            Self::Hertz => "unit:hertz",
            Self::RadianPerSecond => "unit:radian_per_second",
            Self::RadianPerMeter => "unit:radian_per_meter",
            Self::RadianPerMillimeter => "unit:radian_per_millimeter",
            Self::RadianPerInch => "unit:radian_per_inch",
            Self::MeterPerRadian => "unit:meter_per_radian",
            Self::MillimeterPerRadian => "unit:millimeter_per_radian",
            Self::InchPerRadian => "unit:inch_per_radian",
            Self::KilogramSquareMeterPerSquareRadian => "unit:kilogram_square_meter_per_square_radian",
            Self::PoundMassSquareInchPerSquareRadian => "unit:pound_mass_square_inch_per_square_radian",
            Self::PoundMassSquareFootPerSquareRadian => "unit:pound_mass_square_foot_per_square_radian",
            Self::KilogramMeterPerRadian => "unit:kilogram_meter_per_radian",
            Self::PoundMassInchPerRadian => "unit:pound_mass_inch_per_radian",
            Self::PoundMassFootPerRadian => "unit:pound_mass_foot_per_radian",
            Self::SquareSecond => "unit:square_second",
        }
    }

    pub fn definition(self) -> UnitDefinition {
        match self {
            Self::KilonewtonPerMeter => def(self, "kN/m", Dimension::ForcePerLength, Transform::linear(1_000.0)),
            Self::Kilonewton => def(self, "kN", Dimension::Force, Transform::linear(1_000.0)),
            Self::KilonewtonMeter => def(self, "kN*m", Dimension::Moment, Transform::linear(1_000.0)),
            Self::Gigapascal => def(self, "GPa", Dimension::Pressure, Transform::linear(1_000_000_000.0)),
            Self::Bar => def(self, "bar", Dimension::Pressure, Transform::linear(100_000.0)),
            Self::NewtonPerMillimeter => def(self, "N/mm", Dimension::ForcePerLength, Transform::linear(1_000.0)),
            Self::KilonewtonPerMillimeter => def(self, "kN/mm", Dimension::ForcePerLength, Transform::linear(1_000_000.0)),
            Self::PerDegreeFahrenheit => def(self, "1/degF", Dimension::ThermalExpansionCoefficient, Transform::linear(9.0 / 5.0)),
            Self::One => def(self, "1", Dimension::Dimensionless, Transform::linear(1.0)),
            Self::Meter => def(self, "m", Dimension::Length, Transform::linear(1.0)),
            Self::Millimeter => def(self, "mm", Dimension::Length, Transform::linear(0.001)),
            Self::Inch => def(
                self,
                "in",
                Dimension::Length,
                Transform::linear(INCH_IN_METERS),
            ),
            Self::Foot => def(
                self,
                "ft",
                Dimension::Length,
                Transform::linear(FOOT_IN_METERS),
            ),
            Self::Kilogram => def(self, "kg", Dimension::Mass, Transform::linear(1.0)),
            Self::PoundMass => def(
                self,
                "lb",
                Dimension::Mass,
                Transform::linear(POUND_MASS_IN_KILOGRAMS),
            ),
            Self::Second => def(self, "s", Dimension::Time, Transform::linear(1.0)),
            Self::Kelvin => def(self, "K", Dimension::Temperature, Transform::linear(1.0)),
            Self::DegreeCelsius => def(
                self,
                "degC",
                Dimension::Temperature,
                Transform::affine(1.0, CELSIUS_ABSOLUTE_ZERO_OFFSET_K),
            ),
            Self::DegreeFahrenheit => def(
                self,
                "degF",
                Dimension::Temperature,
                Transform::affine(5.0 / 9.0, FAHRENHEIT_ABSOLUTE_ZERO_OFFSET_R * 5.0 / 9.0),
            ),
            Self::DegreeRankine => def(
                self,
                "degR",
                Dimension::Temperature,
                Transform::linear(5.0 / 9.0),
            ),
            Self::KelvinInterval => def(
                self,
                "K",
                Dimension::TemperatureInterval,
                Transform::linear(1.0),
            ),
            Self::DegreeCelsiusInterval => def(
                self,
                "degC",
                Dimension::TemperatureInterval,
                Transform::linear(1.0),
            ),
            Self::DegreeFahrenheitInterval => def(
                self,
                "degF",
                Dimension::TemperatureInterval,
                Transform::linear(5.0 / 9.0),
            ),
            Self::DegreeRankineInterval => def(
                self,
                "degR",
                Dimension::TemperatureInterval,
                Transform::linear(5.0 / 9.0),
            ),
            Self::Radian => def(self, "rad", Dimension::Angle, Transform::linear(1.0)),
            Self::Degree => def(
                self,
                "deg",
                Dimension::Angle,
                Transform::linear(std::f64::consts::PI / 180.0),
            ),
            Self::Newton => def(self, "N", Dimension::Force, Transform::linear(1.0)),
            Self::PoundForce => def(
                self,
                "lbf",
                Dimension::Force,
                Transform::linear(POUND_FORCE_IN_NEWTONS),
            ),
            Self::NewtonPerMeter => def(
                self,
                "N/m",
                Dimension::ForcePerLength,
                Transform::linear(1.0),
            ),
            Self::PoundForcePerFoot => def(
                self,
                "lbf/ft",
                Dimension::ForcePerLength,
                Transform::linear(POUND_FORCE_IN_NEWTONS / FOOT_IN_METERS),
            ),
            Self::PoundForcePerInch => def(
                self,
                "lbf/in",
                Dimension::ForcePerLength,
                Transform::linear(POUND_FORCE_IN_NEWTONS / INCH_IN_METERS),
            ),
            Self::NewtonMeter => def(self, "N*m", Dimension::Moment, Transform::linear(1.0)),
            Self::PoundForceInch => def(
                self,
                "lbf*in",
                Dimension::Moment,
                Transform::linear(POUND_FORCE_IN_NEWTONS * INCH_IN_METERS),
            ),
            Self::PoundForceFoot => def(
                self,
                "lbf*ft",
                Dimension::Moment,
                Transform::linear(POUND_FORCE_IN_NEWTONS * FOOT_IN_METERS),
            ),
            Self::Pascal => def(self, "Pa", Dimension::Pressure, Transform::linear(1.0)),
            Self::Kilopascal => def(self, "kPa", Dimension::Pressure, Transform::linear(1_000.0)),
            Self::Megapascal => def(
                self,
                "MPa",
                Dimension::Pressure,
                Transform::linear(1_000_000.0),
            ),
            Self::Psi => def(
                self,
                "psi",
                Dimension::Pressure,
                Transform::linear(PSI_IN_PASCALS),
            ),
            Self::Ksi => def(
                self,
                "ksi",
                Dimension::Pressure,
                Transform::linear(KSI_IN_PASCALS),
            ),
            Self::SquareMeter => def(self, "m^2", Dimension::Area, Transform::linear(1.0)),
            Self::SquareMillimeter => def(self, "mm^2", Dimension::Area, Transform::linear(1.0e-6)),
            Self::SquareInch => def(
                self,
                "in^2",
                Dimension::Area,
                Transform::linear(SQUARE_INCH_IN_SQUARE_METERS),
            ),
            Self::CubicMeter => def(self, "m^3", Dimension::Volume, Transform::linear(1.0)),
            Self::CubicInch => def(
                self,
                "in^3",
                Dimension::Volume,
                Transform::linear(INCH_IN_METERS * INCH_IN_METERS * INCH_IN_METERS),
            ),
            Self::KilogramPerCubicMeter => {
                def(self, "kg/m^3", Dimension::Density, Transform::linear(1.0))
            }
            Self::PoundMassPerCubicInch => def(
                self,
                "lb/in^3",
                Dimension::Density,
                Transform::linear(
                    POUND_MASS_IN_KILOGRAMS / (INCH_IN_METERS * INCH_IN_METERS * INCH_IN_METERS),
                ),
            ),
            Self::NewtonPerMeterLinear => def(
                self,
                "N/m",
                Dimension::LinearStiffness,
                Transform::linear(1.0),
            ),
            Self::NewtonMeterPerRadian => def(
                self,
                "N*m/rad",
                Dimension::RotationalStiffness,
                Transform::linear(1.0),
            ),
            Self::MeterPerSecond => def(self, "m/s", Dimension::Velocity, Transform::linear(1.0)),
            Self::MeterPerSecondSquared => def(
                self,
                "m/s^2",
                Dimension::Acceleration,
                Transform::linear(1.0),
            ),
            Self::WattPerMeterKelvin => def(
                self,
                "W/(m*K)",
                Dimension::ThermalConductivity,
                Transform::linear(1.0),
            ),
            Self::JoulePerKilogramKelvin => def(
                self,
                "J/(kg*K)",
                Dimension::SpecificHeat,
                Transform::linear(1.0),
            ),
            Self::PerKelvin => def(
                self,
                "1/K",
                Dimension::ThermalExpansionCoefficient,
                Transform::linear(1.0),
            ),
            Self::PerDegreeCelsius => def(
                self,
                "1/degC",
                Dimension::ThermalExpansionCoefficient,
                Transform::linear(1.0),
            ),
            Self::MeterFourth => def(
                self,
                "m^4",
                Dimension::SecondMomentArea,
                Transform::linear(1.0),
            ),
            Self::MillimeterFourth => def(
                self,
                "mm^4",
                Dimension::SecondMomentArea,
                Transform::linear(1.0e-12),
            ),
            Self::InchFourth => def(
                self,
                "in^4",
                Dimension::SecondMomentArea,
                Transform::linear(
                    INCH_IN_METERS * INCH_IN_METERS * INCH_IN_METERS * INCH_IN_METERS,
                ),
            ),
            Self::MeterCubed => def(
                self,
                "m^3",
                Dimension::SectionModulus,
                Transform::linear(1.0),
            ),
            Self::MillimeterCubed => def(
                self,
                "mm^3",
                Dimension::SectionModulus,
                Transform::linear(1.0e-9),
            ),
            Self::InchCubed => def(
                self,
                "in^3",
                Dimension::SectionModulus,
                Transform::linear(INCH_IN_METERS * INCH_IN_METERS * INCH_IN_METERS),
            ),
            Self::KilogramPerMeter => def(
                self,
                "kg/m",
                Dimension::MassPerLength,
                Transform::linear(1.0),
            ),
            Self::PoundMassPerFoot => def(
                self,
                "lb/ft",
                Dimension::MassPerLength,
                Transform::linear(POUND_MASS_IN_KILOGRAMS / FOOT_IN_METERS),
            ),
            Self::SquareMeterPerMeter => def(
                self,
                "m^3/m",
                Dimension::VolumePerLength,
                Transform::linear(1.0),
            ),
            Self::Hertz => def(self, "Hz", Dimension::Frequency, Transform::linear(1.0)),
            Self::RadianPerSecond => def(self, "rad/s", Dimension::AngularFrequency, Transform::linear(1.0)),
            Self::RadianPerMeter => def(self, "rad/m", Dimension::RotationPerLength, Transform::linear(1.0)),
            Self::RadianPerMillimeter => def(self, "rad/mm", Dimension::RotationPerLength, Transform::linear(1_000.0)),
            Self::RadianPerInch => def(
                self,
                "rad/in",
                Dimension::RotationPerLength,
                Transform::linear(1.0 / INCH_IN_METERS),
            ),
            Self::MeterPerRadian => def(self, "m/rad", Dimension::LengthPerRotation, Transform::linear(1.0)),
            Self::MillimeterPerRadian => def(self, "mm/rad", Dimension::LengthPerRotation, Transform::linear(0.001)),
            Self::InchPerRadian => def(
                self,
                "in/rad",
                Dimension::LengthPerRotation,
                Transform::linear(INCH_IN_METERS),
            ),
            Self::KilogramSquareMeterPerSquareRadian => def(
                self,
                "kg*m^2/rad^2",
                Dimension::RotationalGeneralizedMass,
                Transform::linear(1.0),
            ),
            Self::PoundMassSquareInchPerSquareRadian => def(
                self,
                "lb*in^2/rad^2",
                Dimension::RotationalGeneralizedMass,
                Transform::linear(POUND_MASS_IN_KILOGRAMS * SQUARE_INCH_IN_SQUARE_METERS),
            ),
            Self::PoundMassSquareFootPerSquareRadian => def(
                self,
                "lb*ft^2/rad^2",
                Dimension::RotationalGeneralizedMass,
                Transform::linear(POUND_MASS_IN_KILOGRAMS * (FOOT_IN_METERS * FOOT_IN_METERS)),
            ),
            Self::KilogramMeterPerRadian => def(
                self,
                "kg*m/rad",
                Dimension::MassLengthPerRotation,
                Transform::linear(1.0),
            ),
            Self::PoundMassInchPerRadian => def(
                self,
                "lb*in/rad",
                Dimension::MassLengthPerRotation,
                Transform::linear(POUND_MASS_IN_KILOGRAMS * INCH_IN_METERS),
            ),
            Self::PoundMassFootPerRadian => def(
                self,
                "lb*ft/rad",
                Dimension::MassLengthPerRotation,
                Transform::linear(POUND_MASS_IN_KILOGRAMS * FOOT_IN_METERS),
            ),
            Self::SquareSecond => def(self, "s^2", Dimension::TimeSquared, Transform::linear(1.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitDefinition {
    pub id: UnitId,
    pub symbol: &'static str,
    pub dimension: Dimension,
    pub transform_to_canonical: Transform,
    pub canonical: bool,
    pub factor_representation: &'static str,
    pub offset_representation: Option<&'static str>,
    pub provenance: ConversionProvenance,
    pub review_status: ReviewStatus,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub factor: f64,
    pub offset: f64,
    pub kind: TransformKind,
}

impl Transform {
    pub const fn linear(factor: f64) -> Self {
        Self {
            factor,
            offset: 0.0,
            kind: TransformKind::Multiplicative,
        }
    }

    pub const fn affine(factor: f64, offset: f64) -> Self {
        Self {
            factor,
            offset,
            kind: TransformKind::Affine,
        }
    }

    fn to_canonical(self, value: f64) -> f64 {
        value * self.factor + self.offset
    }

    fn canonical_to_unit(self, value: f64) -> f64 {
        (value - self.offset) / self.factor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformKind {
    Identity,
    Multiplicative,
    Affine,
}

impl TransformKind {
    pub fn as_schema_value(self) -> &'static str {
        match self {
            Self::Identity => "identity",
            Self::Multiplicative => "multiplicative",
            Self::Affine => "affine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionProvenance {
    SiCanonical,
    ExactPublicDefinition,
    ConventionalPublicConstant,
    ProjectGovernedDecision,
}

impl ConversionProvenance {
    pub fn as_schema_value(self) -> &'static str {
        match self {
            Self::SiCanonical => "si_canonical",
            Self::ExactPublicDefinition => "exact_public_definition",
            Self::ConventionalPublicConstant => "conventional_public_constant",
            Self::ProjectGovernedDecision => "project_governed_decision",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Accepted,
    Pending,
    Rejected,
    Quarantined,
    Tbd,
}

impl ReviewStatus {
    pub fn as_schema_value(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Pending => "pending",
            Self::Rejected => "rejected",
            Self::Quarantined => "quarantined",
            Self::Tbd => "TBD",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantityKind {
    Absolute,
    Interval,
    Relative,
    Ratio,
    Percentage,
    Coefficient,
    Dimensionless,
    UnitBearing,
    Tbd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureKind {
    Absolute,
    Gauge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PressureReference {
    pub value: f64,
    pub unit: UnitId,
    pub provenance: String,
}

impl PressureReference {
    pub fn new(value: f64, unit: UnitId, provenance: impl Into<String>) -> Result<Self, UnitError> {
        validate_finite("pressure reference", value)?;
        if unit.definition().dimension != Dimension::Pressure {
            return Err(UnitError::DimensionMismatch {
                expected: Dimension::Pressure,
                actual: unit.definition().dimension,
            });
        }
        let provenance = provenance.into();
        if provenance.trim().is_empty() {
            return Err(UnitError::MissingPressureReferenceProvenance);
        }
        Ok(Self {
            value,
            unit,
            provenance,
        })
    }

    pub fn standard_atmosphere(provenance: impl Into<String>) -> Result<Self, UnitError> {
        Self::new(STANDARD_ATMOSPHERE_IN_PASCALS, UnitId::Pascal, provenance)
    }
}

pub fn catalog() -> &'static [UnitId] {
    CATALOG
}

pub fn catalog_definitions() -> impl Iterator<Item = UnitDefinition> {
    CATALOG.iter().copied().map(UnitId::definition)
}

pub fn canonical_unit(dimension: Dimension) -> Option<UnitId> {
    match dimension {
        Dimension::Dimensionless | Dimension::Slope => Some(UnitId::One),
        Dimension::Length | Dimension::Displacement => Some(UnitId::Meter),
        Dimension::Mass => Some(UnitId::Kilogram),
        Dimension::Time => Some(UnitId::Second),
        Dimension::Temperature => Some(UnitId::Kelvin),
        Dimension::TemperatureInterval => Some(UnitId::KelvinInterval),
        Dimension::Angle | Dimension::Rotation => Some(UnitId::Radian),
        Dimension::Force => Some(UnitId::Newton),
        Dimension::ForcePerLength => Some(UnitId::NewtonPerMeter),
        Dimension::Moment => Some(UnitId::NewtonMeter),
        Dimension::Pressure | Dimension::Stress => Some(UnitId::Pascal),
        Dimension::Area => Some(UnitId::SquareMeter),
        Dimension::Volume => Some(UnitId::CubicMeter),
        Dimension::Density => Some(UnitId::KilogramPerCubicMeter),
        Dimension::LinearStiffness => Some(UnitId::NewtonPerMeterLinear),
        Dimension::RotationalStiffness => Some(UnitId::NewtonMeterPerRadian),
        Dimension::Velocity => Some(UnitId::MeterPerSecond),
        Dimension::Acceleration => Some(UnitId::MeterPerSecondSquared),
        Dimension::ThermalConductivity => Some(UnitId::WattPerMeterKelvin),
        Dimension::SpecificHeat => Some(UnitId::JoulePerKilogramKelvin),
        Dimension::ThermalExpansionCoefficient => Some(UnitId::PerKelvin),
        Dimension::SecondMomentArea => Some(UnitId::MeterFourth),
        Dimension::SectionModulus => Some(UnitId::MeterCubed),
        Dimension::MassPerLength => Some(UnitId::KilogramPerMeter),
        Dimension::VolumePerLength => Some(UnitId::SquareMeterPerMeter),
        Dimension::Frequency => Some(UnitId::Hertz),
        Dimension::AngularFrequency => Some(UnitId::RadianPerSecond),
        Dimension::RotationPerLength => Some(UnitId::RadianPerMeter),
        Dimension::LengthPerRotation => Some(UnitId::MeterPerRadian),
        Dimension::RotationalGeneralizedMass => Some(UnitId::KilogramSquareMeterPerSquareRadian),
        Dimension::MassLengthPerRotation => Some(UnitId::KilogramMeterPerRadian),
        Dimension::TimeSquared => Some(UnitId::SquareSecond),
        Dimension::Tbd => None,
    }
}

pub fn unit_by_symbol(symbol: &str, dimension: Dimension) -> Result<UnitId, UnitError> {
    // Legacy project documents used C. Resolve only within explicit temperature
    // semantics, without rewriting persisted representation or catalog symbols.
    let symbol = match (symbol, dimension) {
        ("C", Dimension::Temperature | Dimension::TemperatureInterval) => "degC",
        _ => symbol,
    };
    if let Some(unit) = catalog_definitions()
        .find(|unit| unit.symbol == symbol && unit.dimension == dimension)
        .map(|unit| unit.id)
    {
        return Ok(unit);
    }

    catalog_definitions()
        .find(|unit| unit.symbol == symbol && unit_supports_dimension(unit.dimension, dimension))
        .map(|unit| unit.id)
        .ok_or_else(|| UnitError::UnknownUnit {
            symbol: symbol.to_string(),
            dimension,
        })
}

pub fn convert(value: f64, from: UnitId, to: UnitId) -> Result<f64, UnitError> {
    validate_finite("quantity", value)?;
    let from_def = from.definition();
    let to_def = to.definition();
    if from_def.dimension != to_def.dimension {
        return Err(UnitError::DimensionMismatch {
            expected: from_def.dimension,
            actual: to_def.dimension,
        });
    }
    if from_def.dimension == Dimension::Tbd {
        return Err(UnitError::UnresolvedDimension);
    }
    // Identity is exact after all finite and semantic dimension checks. Routing
    // through an affine offset or scale and back can erase small values or bits.
    if from == to {
        return Ok(value);
    }
    let canonical_value = from_def.transform_to_canonical.to_canonical(value);
    Ok(to_def
        .transform_to_canonical
        .canonical_to_unit(canonical_value))
}

pub fn convert_for_dimension(
    value: f64,
    dimension: Dimension,
    from: UnitId,
    to: UnitId,
) -> Result<f64, UnitError> {
    validate_finite("quantity", value)?;
    let from_def = from.definition();
    let to_def = to.definition();
    if !unit_supports_dimension(from_def.dimension, dimension) {
        return Err(UnitError::DimensionMismatch {
            expected: dimension,
            actual: from_def.dimension,
        });
    }
    if !unit_supports_dimension(to_def.dimension, dimension) {
        return Err(UnitError::DimensionMismatch {
            expected: dimension,
            actual: to_def.dimension,
        });
    }
    if dimension == Dimension::Tbd {
        return Err(UnitError::UnresolvedDimension);
    }
    // Identity is exact after all finite and semantic dimension checks. Routing
    // through an affine offset or scale and back can erase small values or bits.
    if from == to {
        return Ok(value);
    }
    let canonical_value = from_def.transform_to_canonical.to_canonical(value);
    Ok(to_def
        .transform_to_canonical
        .canonical_to_unit(canonical_value))
}

pub fn convert_quantity(
    value: f64,
    from: UnitId,
    to: UnitId,
    quantity_kind: QuantityKind,
) -> Result<f64, UnitError> {
    let dimension = from.definition().dimension;
    match (dimension, quantity_kind) {
        (Dimension::Temperature, QuantityKind::Absolute)
        | (Dimension::TemperatureInterval, QuantityKind::Interval)
        | (Dimension::Pressure, QuantityKind::Absolute | QuantityKind::Relative) => {
            convert(value, from, to)
        }
        (Dimension::Temperature | Dimension::TemperatureInterval | Dimension::Pressure, _) => {
            Err(UnitError::InvalidQuantityKind {
                dimension,
                quantity_kind,
            })
        }
        (_, QuantityKind::UnitBearing) => convert(value, from, to),
        (Dimension::Dimensionless, QuantityKind::Dimensionless | QuantityKind::Ratio) => {
            convert(value, from, to)
        }
        (Dimension::ThermalExpansionCoefficient, QuantityKind::Coefficient) => {
            convert(value, from, to)
        }
        _ => Err(UnitError::InvalidQuantityKind {
            dimension,
            quantity_kind,
        }),
    }
}

pub fn temperature_difference(
    minuend_value: f64,
    minuend_unit: UnitId,
    subtrahend_value: f64,
    subtrahend_unit: UnitId,
    target_interval_unit: UnitId,
) -> Result<f64, UnitError> {
    require_dimension(minuend_unit, Dimension::Temperature)?;
    require_dimension(subtrahend_unit, Dimension::Temperature)?;
    require_dimension(target_interval_unit, Dimension::TemperatureInterval)?;
    let minuend_k = convert(minuend_value, minuend_unit, UnitId::Kelvin)?;
    let subtrahend_k = convert(subtrahend_value, subtrahend_unit, UnitId::Kelvin)?;
    convert(
        minuend_k - subtrahend_k,
        UnitId::KelvinInterval,
        target_interval_unit,
    )
}

pub fn shift_temperature(
    absolute_value: f64,
    absolute_unit: UnitId,
    interval_value: f64,
    interval_unit: UnitId,
    target_absolute_unit: UnitId,
) -> Result<f64, UnitError> {
    require_dimension(absolute_unit, Dimension::Temperature)?;
    require_dimension(interval_unit, Dimension::TemperatureInterval)?;
    require_dimension(target_absolute_unit, Dimension::Temperature)?;
    let absolute_k = convert(absolute_value, absolute_unit, UnitId::Kelvin)?;
    let interval_k = convert(interval_value, interval_unit, UnitId::KelvinInterval)?;
    convert(
        absolute_k + interval_k,
        UnitId::Kelvin,
        target_absolute_unit,
    )
}

pub fn convert_pressure_kind(
    value: f64,
    from_unit: UnitId,
    from_kind: PressureKind,
    to_unit: UnitId,
    to_kind: PressureKind,
    reference: Option<&PressureReference>,
) -> Result<f64, UnitError> {
    require_dimension(from_unit, Dimension::Pressure)?;
    require_dimension(to_unit, Dimension::Pressure)?;
    // Unit identity cannot bypass a gauge/absolute reference change.
    if from_kind == to_kind && from_unit == to_unit {
        return convert(value, from_unit, to_unit);
    }
    let value_pa = convert(value, from_unit, UnitId::Pascal)?;
    let reference_pa = match (from_kind, to_kind) {
        (PressureKind::Absolute, PressureKind::Absolute)
        | (PressureKind::Gauge, PressureKind::Gauge) => 0.0,
        _ => {
            let reference = reference.ok_or(UnitError::MissingPressureReference)?;
            convert(reference.value, reference.unit, UnitId::Pascal)?
        }
    };
    let target_pa = match (from_kind, to_kind) {
        (PressureKind::Absolute, PressureKind::Absolute)
        | (PressureKind::Gauge, PressureKind::Gauge) => value_pa,
        (PressureKind::Gauge, PressureKind::Absolute) => value_pa + reference_pa,
        (PressureKind::Absolute, PressureKind::Gauge) => value_pa - reference_pa,
    };
    convert(target_pa, UnitId::Pascal, to_unit)
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnitError {
    UnknownDimension(String),
    RetiredDimensionAlias {
        alias: &'static str,
        replacement: &'static str,
    },
    UnknownUnit {
        symbol: String,
        dimension: Dimension,
    },
    DimensionMismatch {
        expected: Dimension,
        actual: Dimension,
    },
    InvalidQuantityKind {
        dimension: Dimension,
        quantity_kind: QuantityKind,
    },
    MissingPressureReference,
    MissingPressureReferenceProvenance,
    NonFiniteInput {
        name: &'static str,
        value: f64,
    },
    UnresolvedDimension,
}

impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownDimension(value) => write!(f, "{value} is not an accepted dimension"),
            Self::RetiredDimensionAlias { alias, replacement } => {
                write!(f, "{alias} is retired; use {replacement}")
            }
            Self::UnknownUnit { symbol, dimension } => {
                write!(
                    f,
                    "{symbol} is not in the catalog for {}",
                    dimension.as_str()
                )
            }
            Self::DimensionMismatch { expected, actual } => write!(
                f,
                "dimension mismatch: expected {}, got {}",
                expected.as_str(),
                actual.as_str()
            ),
            Self::InvalidQuantityKind {
                dimension,
                quantity_kind,
            } => write!(
                f,
                "quantity kind {:?} is not valid for {}",
                quantity_kind,
                dimension.as_str()
            ),
            Self::MissingPressureReference => {
                write!(
                    f,
                    "gauge/absolute pressure conversion requires an explicit reference"
                )
            }
            Self::MissingPressureReferenceProvenance => {
                write!(f, "pressure reference requires non-empty provenance")
            }
            Self::NonFiniteInput { name, value } => write!(f, "{name} must be finite, got {value}"),
            Self::UnresolvedDimension => write!(f, "dimension is unresolved"),
        }
    }
}

impl Error for UnitError {}

const CATALOG: &[UnitId] = &[
    UnitId::KilonewtonPerMeter,
    UnitId::Kilonewton,
    UnitId::KilonewtonMeter,
    UnitId::Gigapascal,
    UnitId::Bar,
    UnitId::NewtonPerMillimeter,
    UnitId::KilonewtonPerMillimeter,
    UnitId::PerDegreeFahrenheit,
    UnitId::One,
    UnitId::Meter,
    UnitId::Millimeter,
    UnitId::Inch,
    UnitId::Foot,
    UnitId::Kilogram,
    UnitId::PoundMass,
    UnitId::Second,
    UnitId::Kelvin,
    UnitId::DegreeCelsius,
    UnitId::DegreeFahrenheit,
    UnitId::DegreeRankine,
    UnitId::KelvinInterval,
    UnitId::DegreeCelsiusInterval,
    UnitId::DegreeFahrenheitInterval,
    UnitId::DegreeRankineInterval,
    UnitId::Radian,
    UnitId::Degree,
    UnitId::Newton,
    UnitId::PoundForce,
    UnitId::NewtonPerMeter,
    UnitId::PoundForcePerFoot,
    UnitId::PoundForcePerInch,
    UnitId::NewtonMeter,
    UnitId::PoundForceInch,
    UnitId::PoundForceFoot,
    UnitId::Pascal,
    UnitId::Kilopascal,
    UnitId::Megapascal,
    UnitId::Psi,
    UnitId::Ksi,
    UnitId::SquareMeter,
    UnitId::SquareMillimeter,
    UnitId::SquareInch,
    UnitId::CubicMeter,
    UnitId::CubicInch,
    UnitId::KilogramPerCubicMeter,
    UnitId::PoundMassPerCubicInch,
    UnitId::NewtonPerMeterLinear,
    UnitId::NewtonMeterPerRadian,
    UnitId::MeterPerSecond,
    UnitId::MeterPerSecondSquared,
    UnitId::WattPerMeterKelvin,
    UnitId::JoulePerKilogramKelvin,
    UnitId::PerKelvin,
    UnitId::PerDegreeCelsius,
    UnitId::MeterFourth,
    UnitId::MillimeterFourth,
    UnitId::InchFourth,
    UnitId::MeterCubed,
    UnitId::MillimeterCubed,
    UnitId::InchCubed,
    UnitId::KilogramPerMeter,
    UnitId::PoundMassPerFoot,
    UnitId::SquareMeterPerMeter,
    UnitId::Hertz,
    UnitId::RadianPerSecond,
    UnitId::RadianPerMeter,
    UnitId::RadianPerMillimeter,
    UnitId::RadianPerInch,
    UnitId::MeterPerRadian,
    UnitId::MillimeterPerRadian,
    UnitId::InchPerRadian,
    UnitId::KilogramSquareMeterPerSquareRadian,
    UnitId::PoundMassSquareInchPerSquareRadian,
    UnitId::PoundMassSquareFootPerSquareRadian,
    UnitId::KilogramMeterPerRadian,
    UnitId::PoundMassInchPerRadian,
    UnitId::PoundMassFootPerRadian,
    UnitId::SquareSecond,
];

fn def(
    id: UnitId,
    symbol: &'static str,
    dimension: Dimension,
    transform_to_canonical: Transform,
) -> UnitDefinition {
    let canonical = canonical_unit(dimension) == Some(id);
    UnitDefinition {
        id,
        symbol,
        dimension,
        transform_to_canonical,
        canonical,
        factor_representation: factor_representation(id),
        offset_representation: offset_representation(id),
        provenance: conversion_provenance(id, canonical),
        review_status: ReviewStatus::Accepted,
    }
}

fn conversion_provenance(id: UnitId, canonical: bool) -> ConversionProvenance {
    match id {
        UnitId::PoundForce
        | UnitId::PoundForcePerFoot
        | UnitId::PoundForcePerInch
        | UnitId::PoundForceInch
        | UnitId::PoundForceFoot
        | UnitId::Psi
        | UnitId::Ksi => ConversionProvenance::ConventionalPublicConstant,
        UnitId::NewtonPerMeterLinear
        | UnitId::NewtonMeterPerRadian
        | UnitId::SquareMeterPerMeter
        | UnitId::RadianPerSecond
        | UnitId::RadianPerMeter
        | UnitId::MeterPerRadian
        | UnitId::KilogramSquareMeterPerSquareRadian
        | UnitId::KilogramMeterPerRadian => ConversionProvenance::ProjectGovernedDecision,
        _ if canonical => ConversionProvenance::SiCanonical,
        _ => ConversionProvenance::ExactPublicDefinition,
    }
}

fn offset_representation(id: UnitId) -> Option<&'static str> {
    match id {
        UnitId::DegreeCelsius => Some("273.15 K at 0 degC, exact by definition"),
        UnitId::DegreeFahrenheit => Some("(459.67 * 5/9) K at 0 degF, exact by definition"),
        _ => None,
    }
}

fn factor_representation(id: UnitId) -> &'static str {
    match id {
        UnitId::KilonewtonPerMeter => "1000 (N/m)/(kN/m), exact SI prefix definition",
        UnitId::Kilonewton => "1000 N/kN, exact SI prefix definition",
        UnitId::KilonewtonMeter => "1000 (N*m)/(kN*m), exact SI prefix definition",
        UnitId::Gigapascal => "1000000000 Pa/GPa, exact SI prefix definition",
        UnitId::Bar => "100000 Pa/bar, exact public definition",
        UnitId::NewtonPerMillimeter => "1000 (N/m)/(N/mm), exact SI prefix definition",
        UnitId::KilonewtonPerMillimeter => "1000000 (N/m)/(kN/mm), exact SI prefix definitions",
        UnitId::PerDegreeFahrenheit => "9/5 (1/K)/(1/degF), reciprocal Fahrenheit interval definition",
        UnitId::One => "1, dimensionless identity",
        UnitId::Meter => "1 m/m, SI canonical identity",
        UnitId::Millimeter => "0.001 m/mm, exact SI prefix definition",
        UnitId::Inch => "25.4 mm/in, exact by definition",
        UnitId::Foot => "12 in/ft * 25.4 mm/in, exact by definition",
        UnitId::Kilogram => "1 kg/kg, SI canonical identity",
        UnitId::PoundMass => "0.45359237 kg/lb, exact public definition",
        UnitId::Second => "1 s/s, SI canonical identity",
        UnitId::Kelvin => "1 K/K, SI canonical identity",
        UnitId::DegreeCelsius => "1 K/degC interval, exact by definition",
        UnitId::DegreeFahrenheit => "5/9 K/degF interval, exact by definition",
        UnitId::DegreeRankine => "5/9 K/degR, exact by definition",
        UnitId::KelvinInterval => "1 K/K interval, SI canonical identity",
        UnitId::DegreeCelsiusInterval => "1 K/degC interval, exact by definition",
        UnitId::DegreeFahrenheitInterval => "5/9 K/degF interval, exact by definition",
        UnitId::DegreeRankineInterval => "5/9 K/degR interval, exact by definition",
        UnitId::Radian => "1 rad/rad, SI canonical identity",
        UnitId::Degree => "pi/180 rad/deg, mathematical identity",
        UnitId::Newton => "1 N/N, SI canonical identity",
        UnitId::PoundForce => {
            "0.45359237 kg/lb * 9.80665 m/s^2 per lbf, conventional standard gravity"
        }
        UnitId::NewtonPerMeter => "1 (N/m)/(N/m), SI canonical identity",
        UnitId::PoundForcePerFoot => {
            "4.4482216152605 N/lbf / 0.3048 m/ft, conventional standard gravity"
        }
        UnitId::PoundForcePerInch => {
            "4.4482216152605 N/lbf / 0.0254 m/in, conventional standard gravity"
        }
        UnitId::NewtonMeter => "1 (N*m)/(N*m), SI canonical identity",
        UnitId::PoundForceInch => {
            "4.4482216152605 N/lbf * 0.0254 m/in, conventional standard gravity"
        }
        UnitId::PoundForceFoot => {
            "4.4482216152605 N/lbf * 0.3048 m/ft, conventional standard gravity"
        }
        UnitId::Pascal => "1 Pa/Pa, SI canonical identity",
        UnitId::Kilopascal => "1000 Pa/kPa, exact SI prefix definition",
        UnitId::Megapascal => "1000000 Pa/MPa, exact SI prefix definition",
        UnitId::Psi => "4.4482216152605 N/lbf / (0.0254 m/in)^2, conventional standard gravity",
        UnitId::Ksi => "1000 psi/ksi, conventional public pressure unit",
        UnitId::SquareMeter => "1 m^2/m^2, SI canonical identity",
        UnitId::SquareMillimeter => "(0.001 m/mm)^2, exact SI prefix definition",
        UnitId::SquareInch => "(0.0254 m/in)^2, exact by definition",
        UnitId::CubicMeter => "1 m^3/m^3, SI canonical identity",
        UnitId::CubicInch => "(0.0254 m/in)^3, exact by definition",
        UnitId::KilogramPerCubicMeter => "1 (kg/m^3)/(kg/m^3), SI canonical identity",
        UnitId::PoundMassPerCubicInch => {
            "0.45359237 kg/lb / (0.0254 m/in)^3, exact public definition"
        }
        UnitId::NewtonPerMeterLinear => {
            "1 (N/m)/(N/m), project-governed canonical linear-stiffness binding"
        }
        UnitId::NewtonMeterPerRadian => {
            "1 (N*m/rad)/(N*m/rad), project-governed canonical rotational-stiffness binding"
        }
        UnitId::MeterPerSecond => "1 (m/s)/(m/s), SI canonical identity",
        UnitId::MeterPerSecondSquared => "1 (m/s^2)/(m/s^2), SI canonical identity",
        UnitId::WattPerMeterKelvin => "1 (W/(m*K))/(W/(m*K)), SI canonical identity",
        UnitId::JoulePerKilogramKelvin => "1 (J/(kg*K))/(J/(kg*K)), SI canonical identity",
        UnitId::PerKelvin => "1 (1/K)/(1/K), SI canonical identity",
        UnitId::PerDegreeCelsius => "1 (1/degC)/(1/K), exact Celsius interval definition",
        UnitId::MeterFourth => "1 m^4/m^4, SI canonical identity",
        UnitId::MillimeterFourth => "(0.001 m/mm)^4, exact SI prefix definition",
        UnitId::InchFourth => "(0.0254 m/in)^4, exact by definition",
        UnitId::MeterCubed => "1 m^3/m^3, SI canonical identity",
        UnitId::MillimeterCubed => "(0.001 m/mm)^3, exact SI prefix definition",
        UnitId::InchCubed => "(0.0254 m/in)^3, exact by definition",
        UnitId::KilogramPerMeter => "1 (kg/m)/(kg/m), SI canonical identity",
        UnitId::PoundMassPerFoot => "0.45359237 kg/lb / 0.3048 m/ft, exact public definition",
        UnitId::SquareMeterPerMeter => {
            "1 (m^3/m)/(m^3/m), project-governed canonical volume-per-length binding"
        }
        UnitId::Hertz => "1 Hz/Hz, SI canonical identity",
        UnitId::RadianPerSecond => {
            "1 (rad/s)/(rad/s), project-governed canonical angular-frequency binding"
        }
        UnitId::RadianPerMeter => {
            "1 (rad/m)/(rad/m), project-governed canonical rotation-per-length binding"
        }
        UnitId::RadianPerMillimeter => "1000 (rad/m)/(rad/mm), exact SI prefix definition",
        UnitId::RadianPerInch => "1 / (0.0254 m/in) (rad/m)/(rad/in), exact by definition",
        UnitId::MeterPerRadian => {
            "1 (m/rad)/(m/rad), project-governed canonical length-per-rotation binding"
        }
        UnitId::MillimeterPerRadian => "0.001 (m/rad)/(mm/rad), exact SI prefix definition",
        UnitId::InchPerRadian => "0.0254 (m/rad)/(in/rad), exact by definition",
        UnitId::KilogramSquareMeterPerSquareRadian => {
            "1 (kg*m^2/rad^2)/(kg*m^2/rad^2), project-governed canonical rotational-generalized-mass binding"
        }
        UnitId::PoundMassSquareInchPerSquareRadian => {
            "0.45359237 kg/lb * (0.0254 m/in)^2, exact public definition"
        }
        UnitId::PoundMassSquareFootPerSquareRadian => {
            "0.45359237 kg/lb * (0.3048 m/ft)^2, exact public definition"
        }
        UnitId::KilogramMeterPerRadian => {
            "1 (kg*m/rad)/(kg*m/rad), project-governed canonical mass-length-per-rotation binding"
        }
        UnitId::PoundMassInchPerRadian => "0.45359237 kg/lb * 0.0254 m/in, exact public definition",
        UnitId::PoundMassFootPerRadian => "0.45359237 kg/lb * 0.3048 m/ft, exact public definition",
        UnitId::SquareSecond => "1 s^2/s^2, SI canonical identity",
    }
}

fn require_dimension(unit: UnitId, expected: Dimension) -> Result<(), UnitError> {
    let actual = unit.definition().dimension;
    if actual == expected {
        Ok(())
    } else {
        Err(UnitError::DimensionMismatch { expected, actual })
    }
}

fn validate_finite(name: &'static str, value: f64) -> Result<(), UnitError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(UnitError::NonFiniteInput { name, value })
    }
}

fn unit_supports_dimension(unit_dimension: Dimension, requested: Dimension) -> bool {
    unit_dimension == requested
        || matches!(
            (unit_dimension, requested),
            (Dimension::Length, Dimension::Displacement)
                | (Dimension::Pressure, Dimension::Stress)
                | (Dimension::Angle, Dimension::Rotation)
                | (Dimension::Dimensionless, Dimension::Slope)
                | (Dimension::Area, Dimension::VolumePerLength)
                | (Dimension::ForcePerLength, Dimension::LinearStiffness)
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const REL_TOL: f64 = 1.0e-12;
    const UNITS_SCHEMA: &str = include_str!("../../model-records/schemas/units.schema.json");

    fn assert_close(actual: f64, expected: f64) {
        let scale = expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= REL_TOL * scale,
            "actual={actual}, expected={expected}"
        );
    }

    fn assert_unique(values: &[String], label: &str) {
        let unique = values.iter().collect::<BTreeSet<_>>();
        assert_eq!(
            unique.len(),
            values.len(),
            "{label} contains duplicate values"
        );
    }

    #[test]
    fn schema_dimension_enum_matches_crate_vocabulary() {
        let schema: serde_json::Value =
            serde_json::from_str(UNITS_SCHEMA).expect("units schema is strict JSON");
        let schema_values = schema["$defs"]["DimensionId"]["enum"]
            .as_array()
            .expect("DimensionId enum is present")
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .expect("DimensionId enum value is a string")
                    .to_string()
            })
            .collect::<Vec<_>>();
        let crate_values = DIMENSIONS
            .iter()
            .map(|dimension| dimension.as_str().to_string())
            .collect::<Vec<_>>();

        assert_unique(&schema_values, "schema DimensionId enum");
        assert_unique(&crate_values, "crate Dimension vocabulary");

        let schema_set = schema_values.iter().collect::<BTreeSet<_>>();
        let crate_set = crate_values.iter().collect::<BTreeSet<_>>();
        assert_eq!(schema_set, crate_set);
    }

    #[test]
    fn catalog_definitions_carry_schema_facing_conversion_metadata() {
        let definitions = catalog_definitions().collect::<Vec<_>>();
        let catalog_ids = definitions
            .iter()
            .map(|definition| definition.id.catalog_id().to_string())
            .collect::<Vec<_>>();
        assert_unique(&catalog_ids, "unit catalog ids");
        for definition in &definitions {
            assert!(
                !definition.factor_representation.trim().is_empty(),
                "{:?} is missing factor representation",
                definition.id
            );
            assert_eq!(definition.review_status, ReviewStatus::Accepted);
            if definition.transform_to_canonical.kind == TransformKind::Affine {
                assert!(
                    definition.offset_representation.is_some(),
                    "{:?} is missing affine offset representation",
                    definition.id
                );
            }
        }

        assert!(definitions
            .iter()
            .any(|definition| definition.provenance
                == ConversionProvenance::ConventionalPublicConstant));
        assert!(definitions.iter().any(
            |definition| definition.provenance == ConversionProvenance::ProjectGovernedDecision
        ));
    }

    #[test]
    fn accepted_dimension_vocabulary_includes_force_per_length_and_rejects_retired_aliases() {
        assert_eq!(
            Dimension::from_schema_value("force_per_length").unwrap(),
            Dimension::ForcePerLength
        );
        assert_eq!(
            Dimension::ForcePerLength.vector(),
            Dimension::Force
                .vector()
                .divide(Dimension::Length.vector())
                .unwrap()
        );
        let err = Dimension::from_schema_value("temperature_difference").unwrap_err();
        assert_eq!(
            err,
            UnitError::RetiredDimensionAlias {
                alias: "temperature_difference",
                replacement: "temperature_interval"
            }
        );
    }

    #[test]
    fn catalog_uses_si_canonical_units_with_dual_display_entries() {
        assert_eq!(canonical_unit(Dimension::Length), Some(UnitId::Meter));
        assert_eq!(canonical_unit(Dimension::Pressure), Some(UnitId::Pascal));
        assert_eq!(canonical_unit(Dimension::Temperature), Some(UnitId::Kelvin));
        assert!(UnitId::PerKelvin.definition().canonical);
        assert!(!UnitId::PerDegreeCelsius.definition().canonical);
        assert_eq!(
            UnitId::PerDegreeCelsius.definition().provenance,
            ConversionProvenance::ExactPublicDefinition
        );
        assert_eq!(
            UnitId::PoundForce.definition().provenance,
            ConversionProvenance::ConventionalPublicConstant
        );
        assert_eq!(
            UnitId::NewtonPerMeterLinear.definition().provenance,
            ConversionProvenance::ProjectGovernedDecision
        );
        assert!(UnitId::Inch
            .definition()
            .factor_representation
            .contains("25.4 mm/in"));
        assert_eq!(
            UnitId::Inch.definition().review_status,
            ReviewStatus::Accepted
        );
        assert_eq!(
            unit_by_symbol("psi", Dimension::Pressure).unwrap(),
            UnitId::Psi
        );
        assert_eq!(
            unit_by_symbol("degF", Dimension::TemperatureInterval).unwrap(),
            UnitId::DegreeFahrenheitInterval
        );
        assert_eq!(
            unit_by_symbol("MPa", Dimension::Stress).unwrap(),
            UnitId::Megapascal
        );
    }

    #[test]
    fn multiplicative_conversions_use_reviewed_public_definitions() {
        assert_close(
            convert(1.0, UnitId::Inch, UnitId::Millimeter).unwrap(),
            25.4,
        );
        assert_close(
            convert(1.0, UnitId::PoundForce, UnitId::Newton).unwrap(),
            POUND_FORCE_IN_NEWTONS,
        );
        assert_close(
            convert(1.0, UnitId::Psi, UnitId::Pascal).unwrap(),
            PSI_IN_PASCALS,
        );
        assert_close(
            convert(12.0, UnitId::PoundForceInch, UnitId::PoundForceFoot).unwrap(),
            1.0,
        );
    }

    #[test]
    fn incompatible_dimensions_are_rejected() {
        let err = convert(1.0, UnitId::Meter, UnitId::Newton).unwrap_err();
        assert_eq!(
            err,
            UnitError::DimensionMismatch {
                expected: Dimension::Length,
                actual: Dimension::Force
            }
        );
    }

    #[test]
    fn conversion_can_be_bound_to_semantic_dimensions_with_shared_units() {
        assert_close(
            convert_for_dimension(1.0, Dimension::Stress, UnitId::Megapascal, UnitId::Psi).unwrap(),
            1_000_000.0 / PSI_IN_PASCALS,
        );
        assert_close(
            convert_for_dimension(
                25.4,
                Dimension::Displacement,
                UnitId::Millimeter,
                UnitId::Inch,
            )
            .unwrap(),
            1.0,
        );
    }

    #[test]
    fn absolute_temperature_uses_affine_conversion() {
        assert_close(
            convert(25.0, UnitId::DegreeCelsius, UnitId::Kelvin).unwrap(),
            298.15,
        );
        assert_close(
            convert(68.0, UnitId::DegreeFahrenheit, UnitId::Kelvin).unwrap(),
            293.15,
        );
        assert_close(
            convert(293.15, UnitId::Kelvin, UnitId::DegreeFahrenheit).unwrap(),
            68.0,
        );
    }

    #[test]
    fn temperature_intervals_are_not_offset() {
        assert_close(
            convert(
                18.0,
                UnitId::DegreeFahrenheitInterval,
                UnitId::KelvinInterval,
            )
            .unwrap(),
            10.0,
        );
        assert_close(
            temperature_difference(
                30.0,
                UnitId::DegreeCelsius,
                50.0,
                UnitId::DegreeFahrenheit,
                UnitId::DegreeCelsiusInterval,
            )
            .unwrap(),
            20.0,
        );
        assert_close(
            shift_temperature(
                20.0,
                UnitId::DegreeCelsius,
                18.0,
                UnitId::DegreeFahrenheitInterval,
                UnitId::DegreeCelsius,
            )
            .unwrap(),
            30.0,
        );
    }

    #[test]
    fn pressure_unit_conversion_does_not_change_gauge_absolute_kind() {
        assert_close(
            convert_pressure_kind(
                100.0,
                UnitId::Kilopascal,
                PressureKind::Gauge,
                UnitId::Psi,
                PressureKind::Gauge,
                None,
            )
            .unwrap(),
            100_000.0 / PSI_IN_PASCALS,
        );
    }

    #[test]
    fn gauge_absolute_pressure_conversion_requires_explicit_reference() {
        let err = convert_pressure_kind(
            50.0,
            UnitId::Kilopascal,
            PressureKind::Gauge,
            UnitId::Kilopascal,
            PressureKind::Absolute,
            None,
        )
        .unwrap_err();
        assert_eq!(err, UnitError::MissingPressureReference);

        let reference = PressureReference::standard_atmosphere("public conventional constant")
            .expect("reference pressure");
        assert_close(
            convert_pressure_kind(
                50.0,
                UnitId::Kilopascal,
                PressureKind::Gauge,
                UnitId::Kilopascal,
                PressureKind::Absolute,
                Some(&reference),
            )
            .unwrap(),
            151.325,
        );
    }

    #[test]
    fn quantity_kind_blocks_temperature_scale_interval_mixups() {
        let err = convert_quantity(
            10.0,
            UnitId::DegreeCelsius,
            UnitId::Kelvin,
            QuantityKind::Interval,
        )
        .unwrap_err();
        assert_eq!(
            err,
            UnitError::InvalidQuantityKind {
                dimension: Dimension::Temperature,
                quantity_kind: QuantityKind::Interval
            }
        );

        let err = convert_quantity(
            10.0,
            UnitId::DegreeCelsius,
            UnitId::Kelvin,
            QuantityKind::UnitBearing,
        )
        .unwrap_err();
        assert_eq!(
            err,
            UnitError::InvalidQuantityKind {
                dimension: Dimension::Temperature,
                quantity_kind: QuantityKind::UnitBearing
            }
        );

        let err = convert_quantity(
            100.0,
            UnitId::Kilopascal,
            UnitId::Psi,
            QuantityKind::UnitBearing,
        )
        .unwrap_err();
        assert_eq!(
            err,
            UnitError::InvalidQuantityKind {
                dimension: Dimension::Pressure,
                quantity_kind: QuantityKind::UnitBearing
            }
        );
    }

    #[test]
    fn practical_units_have_independent_numeric_conversion_witnesses() {
        for (symbol, dimension, canonical, expected) in [
            ("kN/m", Dimension::ForcePerLength, UnitId::NewtonPerMeter, 1000.0),
            ("kN", Dimension::Force, UnitId::Newton, 1000.0),
            ("kN*m", Dimension::Moment, UnitId::NewtonMeter, 1000.0),
            ("GPa", Dimension::Stress, UnitId::Pascal, 1_000_000_000.0),
            ("bar", Dimension::Pressure, UnitId::Pascal, 100_000.0),
            ("N/mm", Dimension::LinearStiffness, UnitId::NewtonPerMeterLinear, 1000.0),
            ("kN/mm", Dimension::LinearStiffness, UnitId::NewtonPerMeterLinear, 1_000_000.0),
            ("1/degF", Dimension::ThermalExpansionCoefficient, UnitId::PerKelvin, 1.8),
        ] {
            let unit = unit_by_symbol(symbol, dimension).unwrap();
            assert_close(convert_for_dimension(1.0, dimension, unit, canonical).unwrap(), expected);
            assert_close(convert_for_dimension(expected, dimension, canonical, unit).unwrap(), 1.0);
        }
        assert!(unit_by_symbol("kN", Dimension::Moment).is_err());
        assert!(unit_by_symbol("1/degF", Dimension::TemperatureInterval).is_err());
        assert!(unit_by_symbol("barg", Dimension::Pressure).is_err());
        assert!(unit_by_symbol("bara", Dimension::Pressure).is_err());
        assert_eq!(convert_pressure_kind(1.0, UnitId::Bar, PressureKind::Gauge,
            UnitId::Pascal, PressureKind::Absolute, None).unwrap_err(), UnitError::MissingPressureReference);
    }

    /// Model document 0.9.0's dynamics units (DEL-02-01 Design `model-document-0.9.0.md` §2.4):
    /// each display unit's definitional factor (0.0254 m/in, 0.3048 m/ft, 0.45359237 kg/lb),
    /// written out independently, converts to the canonical unit and back.
    #[test]
    fn dynamics_units_have_definitional_conversion_witnesses() {
        for (symbol, dimension, canonical, expected) in [
            ("rad/mm", Dimension::RotationPerLength, UnitId::RadianPerMeter, 1000.0),
            ("rad/in", Dimension::RotationPerLength, UnitId::RadianPerMeter, 39.370078740157480),
            ("mm/rad", Dimension::LengthPerRotation, UnitId::MeterPerRadian, 0.001),
            ("in/rad", Dimension::LengthPerRotation, UnitId::MeterPerRadian, 0.0254),
            ("lb*in^2/rad^2", Dimension::RotationalGeneralizedMass, UnitId::KilogramSquareMeterPerSquareRadian, 0.0002926396534292),
            ("lb*ft^2/rad^2", Dimension::RotationalGeneralizedMass, UnitId::KilogramSquareMeterPerSquareRadian, 0.0421401100938048),
        ] {
            let unit = unit_by_symbol(symbol, dimension).unwrap();
            assert!(!unit.definition().canonical, "{symbol}");
            assert_eq!(unit.definition().provenance, ConversionProvenance::ExactPublicDefinition, "{symbol}");
            assert_close(convert_for_dimension(1.0, dimension, unit, canonical).unwrap(), expected);
            assert_close(convert_for_dimension(expected, dimension, canonical, unit).unwrap(), 1.0);
        }
        for (dimension, symbol, vector) in [
            (Dimension::Frequency, "Hz", DimensionVector::new(0, 0, -1, 0, 0)),
            (Dimension::AngularFrequency, "rad/s", DimensionVector::new(0, 0, -1, 0, 1)),
            (Dimension::RotationPerLength, "rad/m", DimensionVector::new(-1, 0, 0, 0, 1)),
            (Dimension::LengthPerRotation, "m/rad", DimensionVector::new(1, 0, 0, 0, -1)),
            (Dimension::RotationalGeneralizedMass, "kg*m^2/rad^2", DimensionVector::new(2, 1, 0, 0, -2)),
        ] {
            let canonical = canonical_unit(dimension).unwrap();
            assert_eq!(canonical.definition().symbol, symbol);
            assert!(canonical.definition().canonical);
            assert_eq!(dimension.vector(), vector);
            assert_eq!(Dimension::from_schema_value(dimension.as_str()).unwrap(), dimension);
        }
        // Named dimensions: angular frequency never converts to Hz, and there is no plain kg*m^2.
        assert!(convert(1.0, UnitId::RadianPerSecond, UnitId::Hertz).is_err());
        assert!(unit_by_symbol("rad/s", Dimension::Frequency).is_err());
        assert!(unit_by_symbol("Hz", Dimension::AngularFrequency).is_err());
        assert!(unit_by_symbol("kg*m^2", Dimension::RotationalGeneralizedMass).is_err());
        assert_eq!(catalog_definitions().filter(|unit| unit.dimension == Dimension::Frequency).count(), 1);
        assert_eq!(catalog_definitions().filter(|unit| unit.dimension == Dimension::AngularFrequency).count(), 1);
    }

    /// The mass matrix's translation–rotation coupling (DEL-04-09 Design `modal-analysis.md`
    /// §5.3.5; the D-01 engineering extension of 2026-11-04): each display unit's definitional factor
    /// (0.45359237 kg/lb times 0.0254 m/in or 0.3048 m/ft), written out independently,
    /// converts to the canonical unit and back.
    #[test]
    fn mass_length_per_rotation_units_have_definitional_conversion_witnesses() {
        for (symbol, dimension, canonical, expected) in [
            ("lb*in/rad", Dimension::MassLengthPerRotation, UnitId::KilogramMeterPerRadian, 0.011521246198),
            ("lb*ft/rad", Dimension::MassLengthPerRotation, UnitId::KilogramMeterPerRadian, 0.138254954376),
        ] {
            let unit = unit_by_symbol(symbol, dimension).unwrap();
            assert!(!unit.definition().canonical, "{symbol}");
            assert_eq!(unit.definition().provenance, ConversionProvenance::ExactPublicDefinition, "{symbol}");
            assert_close(convert_for_dimension(1.0, dimension, unit, canonical).unwrap(), expected);
            assert_close(convert_for_dimension(expected, dimension, canonical, unit).unwrap(), 1.0);
        }
        let canonical = canonical_unit(Dimension::MassLengthPerRotation).unwrap();
        assert_eq!(canonical, UnitId::KilogramMeterPerRadian);
        assert_eq!(canonical.catalog_id(), "unit:kilogram_meter_per_radian");
        assert_eq!(canonical.definition().symbol, "kg*m/rad");
        assert!(canonical.definition().canonical);
        assert_eq!(canonical.definition().provenance, ConversionProvenance::ProjectGovernedDecision);
        assert_eq!(UnitId::PoundMassInchPerRadian.catalog_id(), "unit:pound_mass_inch_per_radian");
        assert_eq!(UnitId::PoundMassFootPerRadian.catalog_id(), "unit:pound_mass_foot_per_radian");
        assert_eq!(Dimension::MassLengthPerRotation.vector(), DimensionVector::new(1, 1, 0, 0, -1));
        assert_eq!(Dimension::from_schema_value("mass_length_per_rotation").unwrap(), Dimension::MassLengthPerRotation);
        // A named dimension: no unit of another dimension with a near vector serves it, and
        // it serves no other dimension.
        assert!(unit_by_symbol("kg*m", Dimension::MassLengthPerRotation).is_err());
        assert!(unit_by_symbol("kg*m/rad", Dimension::Mass).is_err());
        assert!(unit_by_symbol("kg*m/rad", Dimension::RotationalGeneralizedMass).is_err());
        assert!(convert(1.0, UnitId::KilogramMeterPerRadian, UnitId::Kilogram).is_err());
        assert!(convert(1.0, UnitId::KilogramMeterPerRadian, UnitId::KilogramSquareMeterPerSquareRadian).is_err());
        assert_eq!(catalog_definitions().filter(|unit| unit.dimension == Dimension::MassLengthPerRotation).count(), 3);
    }

    /// The diagonally scaled mass of a modal pencil (DEL-04-09 Design `modal-analysis.md`
    /// §5.3.5; the D-01 engineering extension of 2026-11-04): one canonical unit, s^2, and no
    /// display unit; a named dimension that no other dimension's unit serves.
    #[test]
    fn time_squared_has_one_canonical_unit_and_is_matched_by_name() {
        let canonical = canonical_unit(Dimension::TimeSquared).unwrap();
        assert_eq!(canonical, UnitId::SquareSecond);
        assert_eq!(canonical.catalog_id(), "unit:square_second");
        let definition = canonical.definition();
        assert_eq!((definition.symbol, definition.dimension, definition.canonical), ("s^2", Dimension::TimeSquared, true));
        assert_eq!(definition.provenance, ConversionProvenance::SiCanonical);
        assert_eq!(unit_by_symbol("s^2", Dimension::TimeSquared).unwrap(), UnitId::SquareSecond);
        assert_close(convert_for_dimension(1.0, Dimension::TimeSquared, canonical, canonical).unwrap(), 1.0);
        assert_eq!(Dimension::TimeSquared.vector(), DimensionVector::new(0, 0, 2, 0, 0));
        assert_eq!(Dimension::from_schema_value("time_squared").unwrap(), Dimension::TimeSquared);
        assert_eq!(catalog_definitions().filter(|unit| unit.dimension == Dimension::TimeSquared).count(), 1);
        // By name: s is not s^2, and s^2 serves neither time nor the dimensionless family.
        assert!(unit_by_symbol("s", Dimension::TimeSquared).is_err());
        assert!(unit_by_symbol("s^2", Dimension::Time).is_err());
        assert!(unit_by_symbol("1", Dimension::TimeSquared).is_err());
        assert!(convert(1.0, UnitId::SquareSecond, UnitId::Second).is_err());
        assert!(convert(1.0, UnitId::SquareSecond, UnitId::One).is_err());
    }

    #[test]
    fn legacy_c_is_dimension_scoped_and_keeps_absolute_interval_semantics() {
        let absolute = unit_by_symbol("C", Dimension::Temperature).unwrap();
        let interval = unit_by_symbol("C", Dimension::TemperatureInterval).unwrap();
        assert_eq!(absolute.definition().symbol, "degC");
        assert_eq!(interval.definition().symbol, "degC");
        assert_close(convert(0.0, absolute, UnitId::Kelvin).unwrap(), 273.15);
        assert_close(convert(10.0, interval, UnitId::KelvinInterval).unwrap(), 10.0);
        assert!(convert(10.0, absolute, UnitId::KelvinInterval).is_err());
        assert!(convert(10.0, interval, UnitId::Kelvin).is_err());
        for dimension in DIMENSIONS {
            if !matches!(dimension, Dimension::Temperature | Dimension::TemperatureInterval) {
                assert!(unit_by_symbol("C", *dimension).is_err());
            }
        }
    }

    #[test]
    fn same_unit_identity_preserves_bits_without_canonical_round_trip() {
        // Mathematical identity witnesses, including a scale round-trip counterexample.
        for value in [1.0e-16, -1.0e-16, f64::from_bits(1), f64::from_bits(0x3fd12345679b3fe0)] {
            for &unit in catalog() {
                let dimension = unit.definition().dimension;
                assert_eq!(convert(value, unit, unit).unwrap().to_bits(), value.to_bits());
                assert_eq!(convert_for_dimension(value, dimension, unit, unit).unwrap().to_bits(), value.to_bits());
            }
        }
        let c = unit_by_symbol("C", Dimension::Temperature).unwrap();
        let deg_c = unit_by_symbol("degC", Dimension::Temperature).unwrap();
        assert_eq!(convert(1.0e-16, c, deg_c).unwrap().to_bits(), 1.0e-16_f64.to_bits());
    }

    #[test]
    fn identity_does_not_bypass_finite_dimension_offset_or_pressure_kind_validation() {
        assert!(convert(f64::NAN, UnitId::DegreeCelsius, UnitId::DegreeCelsius).is_err());
        assert!(convert_for_dimension(f64::INFINITY, Dimension::Stress, UnitId::Megapascal, UnitId::Megapascal).is_err());
        assert!(convert_for_dimension(1.0, Dimension::Force, UnitId::Meter, UnitId::Meter).is_err());
        assert!(convert_for_dimension(1.0, Dimension::TemperatureInterval, UnitId::DegreeCelsius, UnitId::DegreeCelsius).is_err());
        assert!(convert(1.0, UnitId::DegreeCelsius, UnitId::DegreeCelsiusInterval).is_err());
        let value = f64::from_bits(0x3fd12345679b3fe0);
        assert_eq!(convert_pressure_kind(value, UnitId::Megapascal, PressureKind::Gauge, UnitId::Megapascal, PressureKind::Gauge, None).unwrap().to_bits(), value.to_bits());
        assert_eq!(convert_pressure_kind(value, UnitId::Megapascal, PressureKind::Gauge, UnitId::Megapascal, PressureKind::Absolute, None).unwrap_err(), UnitError::MissingPressureReference);
        assert!(convert_pressure_kind(1.0, UnitId::Meter, PressureKind::Gauge, UnitId::Meter, PressureKind::Gauge, None).is_err());
        // Preserve the existing different-unit overflow rejection.
        assert!(convert_pressure_kind(1e308, UnitId::Megapascal, PressureKind::Gauge, UnitId::Pascal, PressureKind::Gauge, None).is_err());
    }

    #[test]
    fn nonfinite_values_are_rejected() {
        let err = convert(f64::NAN, UnitId::Meter, UnitId::Foot).unwrap_err();
        match err {
            UnitError::NonFiniteInput { name, value } => {
                assert_eq!(name, "quantity");
                assert!(value.is_nan());
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }
}
