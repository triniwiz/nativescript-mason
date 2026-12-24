//
//  Enums.swift
//  Mason
//
//  Created by Osei Fortune on 28/11/2022.
//

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import FontManager

@objc(MasonDimensionCompatType)
public enum MasonDimensionCompatType: Int, RawRepresentable, Codable {
  case Auto
  case Points
  case Percent
  case MinContent
  case MaxContent
  case FitContent
  case FitContentPoints
  case FitContentPercent
  case Stretch
  case Content
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Auto:
      return 0
    case .Points:
      return 1
    case .Percent:
      return 2
    case .MinContent:
      return 3
    case .MaxContent:
      return 4
    case .FitContent:
      return 5
    case .FitContentPoints:
      return 6
    case .FitContentPercent:
      return 7
    case .Stretch:
      return 8
    case .Content:
      return 9
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Auto
    case 1:
      self = .Points
    case 2:
      self = .Percent
    case 3:
      self = .MinContent
    case 4:
      self = .MaxContent
    case 5:
      self = .FitContent
    case 6:
      self = .FitContentPoints
    case 7:
      self = .FitContentPercent
    case 8:
      self = .Stretch
    case 9:
      self = .Content
    default:
      return nil
    }
  }
}



@objc(MasonLengthPercentageAutoCompatType)
public enum MasonLengthPercentageAutoCompatType: Int, RawRepresentable, Codable {
  case Auto
  case Points
  case Percent
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Auto:
      return 0
    case .Points:
      return 1
    case .Percent:
      return 2
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Auto
    case 1:
      self = .Points
    case 2:
      self = .Percent
    default:
      return nil
    }
  }
}


@objc(MasonLengthPercentageCompatType)
public enum MasonLengthPercentageCompatType: Int, RawRepresentable, Codable {
  case Points
  case Percent
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Points:
      return 0
    case .Percent:
      return 1
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Points
    case 1:
      self = .Percent
    default:
      return nil
    }
  }
}


@objc(MasonBoxSizing)
public enum BoxSizing: Int, RawRepresentable {
  case BorderBox
  case ContentBox
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .BorderBox:
      return 0
    case .ContentBox:
      return 1
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .BorderBox
    case 1:
      self = .ContentBox
    default:
      return nil
    }
  }
}


@objc(MasonAlign)
public enum Align: Int, RawRepresentable {
  case Auto
  case Left
  case Right
  case Center
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Auto:
      return 0
    case .Left:
      return 1
    case .Right:
      return 2
    case .Center:
      return 3
    }
  }
  
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Auto
    case 1:
      self = .Left
    case 2:
      self = .Right
    case 3:
      self = .Center
    default:
      return nil
    }
  }
}

@objc(MasonTextAlign)
public enum TextAlign: Int, RawRepresentable {
  case Auto
  case Left
  case Right
  case Center
  case Justify
  case Start
  case End
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Auto:
      return 0
    case .Left:
      return 1
    case .Right:
      return 2
    case .Center:
      return 3
    case .Justify:
      return 4
    case .Start:
      return 5
    case .End:
      return 6
    }
  }
  
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Auto
    case 1:
      self = .Left
    case 2:
      self = .Right
    case 3:
      self = .Center
    case 4:
      self = .Justify
    case 5:
      self = .Start
    case 6:
      self = .End
    default:
      return nil
    }
  }
}


let decoder = JSONDecoder()
let encoder = JSONEncoder()

public func MasonDimensionFromPoints(value: Float) -> MasonDimension {
  return .Points(value)
}

public func MasonDimensionFromPercent(value: Float) -> MasonDimension {
  return .Percent(value)
}

public let MasonDimensionAuto = MasonDimension.Auto



public enum MasonDimension: Codable, Equatable {
  case Auto
  case Points(Float)
  case Percent(Float)
  case MinContent
  case MaxContent
  case FitContent
  case FitContentPoints(Float)
  case FitContentPercent(Float)
  case Stretch
  case Content
  
  
  public enum Kind: RawRepresentable {
    case Auto
    case Points
    case Percent
    case MinContent
    case MaxContent
    case FitContent
    case FitContentPoints
    case FitContentPercent
    case Stretch
    case Content
    
    public typealias RawValue = Int8
    
    public init?(rawValue: Int8) {
      switch(rawValue){
      case 0:
        self = .Auto
      case 1:
        self = .Points
      case 2:
        self = .Percent
      case 3:
        self = .MinContent
      case 4:
        self = .MaxContent
      case 5:
        self = .FitContent
      case 6:
        self = .FitContentPoints
      case 7:
        self = .FitContentPercent
      case 8:
        self = .Stretch
      case 9:
        self = .Content
      default:
        return nil
      }
    }
    
    public var rawValue: Int8 {
      switch(self){
      case .Auto:
        return 0
      case .Points:
        return 1
      case .Percent:
        return 2
      case .MinContent:
        return 3
      case .MaxContent:
        return 4
      case .FitContent:
        return 5
      case .FitContentPoints:
        return 6
      case .FitContentPercent:
        return 7
      case .Stretch:
        return 8
      case .Content:
        return 9
      }
    }
  }
  
  
  static func fromValueType(_ value: Float, _ type: Int8) -> MasonDimension? {
    return fromValueType(value, Int(type))
  }
  
  
  static func fromValueType(_ value: Float, _ type: Int) -> MasonDimension? {
    switch(type){
    case Int(StyleKeys.CALC_TYPE):
      return Percent(value)
    case 0:
      return Auto
    case 1:
      return Points(value)
    case 2:
      return Percent(value)
    case 3:
      return MinContent
    case 4:
      return MaxContent
    case 5:
      return FitContent
    case 6:
      return FitContentPoints(value)
    case 7:
      return FitContentPercent(value)
    case 8:
      return Stretch
    case 9:
      return Content
    default:
      return nil
    }
  }
  
  internal var isZero: Bool {
    get {
      switch(self){
      case .Auto:
        return false
      case .Points(let value):
        return value <= 0
      case .Percent(let value):
        return value <= 0
      case .FitContentPoints(let value):
        return value <= 0
      case .FitContentPercent(let value):
        return value <= 0
      default:
        return false
      }
    }
  }
  
  internal var type: Int8 {
    get {
      switch (self) {
      case .Auto: return Kind.Auto.rawValue
      case .Points: return Kind.Points.rawValue
      case .Percent: return Kind.Percent.rawValue
      case .MinContent: return Kind.MinContent.rawValue
      case .MaxContent: return Kind.MaxContent.rawValue
      case .FitContent: return Kind.FitContent.rawValue
      case .FitContentPoints: return Kind.FitContentPoints.rawValue
      case .FitContentPercent: return Kind.FitContentPercent.rawValue
      case .Stretch: return Kind.Stretch.rawValue
      case .Content: return Kind.Content.rawValue
      }
    }
  }
  
  internal var value: Float {
    get {
      
      switch (self) {
      case .Points(let points): return points
      case .Percent(let percent): return percent
      case .FitContentPoints(let points): return points
      case .FitContentPercent(let percent): return percent
      case .Auto: return 0
      default: return 0
      }
    }
  }
  
  
  public var cssValue: String {
    get {
      switch(self){
      case .Points(let points):
        return "\(points)px"
      case .Percent(let percent):
        return "\(percent)%"
      case .Auto:
        return "auto"
      case .MinContent:
        return "min-content"
      case .MaxContent:
        return "max-content"
      case .FitContent:
        return "fit-content"
      case .FitContentPoints(let points):
        return "fit-content(\(points)px)"
      case .FitContentPercent(let percent):
        return "fit-content(\(percent)%)"
      case .Stretch:
        return "stretch"
      case .Content:
        return "content"
      }
    }
  }
  
  public var jsonValue: String? {
    do {
      return try String(data: encoder.encode(self), encoding: .utf8)
    }catch {return nil}
  }
  
  
  public init(from decoder: Decoder) throws {
    do {
      let container = try decoder.singleValueContainer()
      let value = try container.decode(String.self)
      switch(value){
      case "auto":
        self = .Auto
        break
      case "min-content":
        self = .MinContent
        break
      case "max-content":
        self = .MaxContent
        break
      case "fit-content":
        self = .FitContent
        break
      case "stretch":
        self = .Stretch
        break
      case "content":
        self = .Content
        break
      default:
        // todo
        // throw invaild ??
        self = .Percent(0)
        break
      }
    }catch {
      // should be an object
      
      let values = try decoder.container(keyedBy: CodingKeys.self)
      let value = try values.decode(Float.self, forKey: .value)
      let type = try values.decode(String.self, forKey: .unit)
      
      switch(type){
      case "px":
        self = .Points(value)
        break
      case "dip":
        self = .Points(value * NSCMason.scale)
        break
      case "%", "percent":
        self = .Percent(value)
        break
      case "fit-content-px", "fit-content-points":
        self = .FitContentPoints(value)
        break
      case "fit-content-%", "fit-content-percent":
        self = .FitContentPercent(value)
        break
        
      default:
        // todo
        // throw ???
        self = .Percent(0)
        break
      }
    }
  }
  
  public func encode(to encoder: Encoder) throws {
    switch(self){
    case .Points:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("px", forKey: .unit)
    case .Percent:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("%", forKey: .unit)
    case .Auto:
      var container = encoder.singleValueContainer()
      try container.encode("auto")
      break
    case .MinContent:
      var container = encoder.singleValueContainer()
      try container.encode("min-content")
    case .MaxContent:
      var container = encoder.singleValueContainer()
      try container.encode("max-content")
    case .FitContent:
      var container = encoder.singleValueContainer()
      try container.encode("fit-content")
    case .FitContentPoints:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("fit-content-points", forKey: .unit)
    case .FitContentPercent:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("fit-content-percent", forKey: .unit)
    case .Stretch:
      var container = encoder.singleValueContainer()
      try container.encode("stretch")
    case .Content:
      var container = encoder.singleValueContainer()
      try container.encode("content")
    }
  }
  
  enum CodingKeys: String, CodingKey {
    case value
    case unit
  }
}


public func MasonLengthPercentageFromPoints(value: Float) -> MasonLengthPercentage {
  return .Points(value)
}

public func MasonLengthPercentageFromPercent(value: Float) -> MasonLengthPercentage {
  return .Percent(value)
}

public let MasonLengthPercentageZero = MasonLengthPercentage.Points(0)


public enum MasonLengthPercentage: Codable, Equatable {
  case Points(Float)
  case Percent(Float)
  case Zero

  var isPercent: Bool {
    if case .Percent = self { return true }
    return false
  }
  
  
  func resolve(relativeTo: Float) -> Float {
    switch (self) {
    case .Points(let points): return points / NSCMason.scale
    case .Percent(let percent): return percent * relativeTo
    case .Zero: return 0
    }
  }
  
  
  static func fromValueType(_ value: Float, _ type: Int8) -> MasonLengthPercentage? {
   return fromValueType(value, Int(type))
  }
  
  static func fromValueType(_ value: Float, _ type: Int) -> MasonLengthPercentage? {
    switch(type){
    case Int(StyleKeys.CALC_TYPE):
      return Percent(value)
    case 0:
      return Points(value)
    case 1:
      return Percent(value)
    default:
      return nil
    }
  }
  
  internal var type: Int8 {
    get {
      switch (self) {
      case .Points: return 0
      case .Percent: return 1
      case .Zero: return 0
      }
    }
  }
  
  internal var value: Float {
    get {
      switch (self) {
      case .Points(let points): return points
      case .Percent(let percent): return percent
      case .Zero: return 0
      }
    }
  }
  
  
  public var cssValue: String {
    get {
      switch(self){
      case .Points(let points):
        return "\(points)px"
      case .Percent(let percent):
        return "\(percent)%"
      case .Zero:
        return "0px"
      }
    }
  }
  
  public var jsonValue: String? {
    do {
      return try String(data: encoder.encode(self), encoding: .utf8)
    }catch {return nil}
  }
  
  
  public init(from decoder: Decoder) throws {
    // should be an object
    
    let values = try decoder.container(keyedBy: CodingKeys.self)
    let value = try values.decode(Float.self, forKey: .value)
    let type = try values.decode(String.self, forKey: .unit)
    
    switch(type){
    case "px":
      self = .Points(value)
      break
    case "dip":
      self = .Points(value * NSCMason.scale)
      break
    case "%", "percent":
      self = .Percent(value)
      break
      
    default:
      // todo
      // throw ???
      self = .Percent(0)
      break
    }
  }
  
  public func encode(to encoder: Encoder) throws {
    switch(self){
    case .Points:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("px", forKey: .unit)
    case .Percent:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("%", forKey: .unit)
    case .Zero:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(0, forKey: .value)
      try container.encode("px", forKey: .unit)
    }
  }
  
  enum CodingKeys: String, CodingKey {
    case value
    case unit
  }
}


public func MasonLengthPercentageAutoFromPoints(value: Float) -> MasonLengthPercentageAuto {
  return .Points(value)
}

public func MasonLengthPercentageAutoFromPercent(value: Float) -> MasonLengthPercentageAuto {
  return .Percent(value)
}

public let MasonLengthPercentageAutoAuto = MasonLengthPercentageAuto.Auto

public let MasonLengthPercentageAutoZero = MasonLengthPercentageAuto.Points(0)


public enum MasonLengthPercentageAuto: Codable, Equatable {
  case Auto
  case Points(Float)
  case Percent(Float)
  case Zero
  
  static func fromValueType(_ value: Float, _ type: Int8) -> MasonLengthPercentageAuto? {
    return fromValueType(value, Int(type))
  }
  
  static func fromValueType(_ value: Float, _ type: Int) -> MasonLengthPercentageAuto? {
    switch(type){
    case Int(StyleKeys.CALC_TYPE):
      return Percent(value)
    case 0:
      return Auto
    case 1:
      return Points(value)
    case 2:
      return Percent(value)
    default:
      return nil
    }
  }
  
  internal var type: Int8 {
    get {
      switch (self) {
      case .Auto: return 0
      case .Points: return 1
      case .Percent: return 2
      case .Zero: return 1
      }
    }
  }
  
  internal var value: Float {
    get {
      
      switch (self) {
      case .Points(let points): return points
      case .Percent(let percent): return percent
      case .Auto: return 0
      case .Zero: return 0
      }
    }
  }
  
  
  public var cssValue: String {
    get {
      switch(self){
      case .Points(let points):
        return "\(points)px"
      case .Percent(let percent):
        return "\(percent)%"
      case .Auto:
        return "auto"
      case .Zero:
        return "0px"
      }
    }
  }
  
  public var jsonValue: String? {
    do {
      return try String(data: encoder.encode(self), encoding: .utf8)
    }catch {return nil}
  }
  
  
  public init(from decoder: Decoder) throws {
    do {
      let container = try decoder.singleValueContainer()
      let value = try container.decode(String.self)
      switch(value){
      case "auto":
        self = .Auto
        break
      default:
        // todo
        // throw invaild ??
        self = .Percent(0)
        break
      }
    }catch {
      // should be an object
      
      let values = try decoder.container(keyedBy: CodingKeys.self)
      let value = try values.decode(Float.self, forKey: .value)
      let type = try values.decode(String.self, forKey: .unit)
      
      switch(type){
      case "px":
        self = .Points(value)
        break
      case "dip":
        self = .Points(value * NSCMason.scale)
        break
      case "%", "percent":
        self = .Percent(value)
        break
        
      default:
        // todo
        // throw ???
        self = .Percent(0)
        break
      }
    }
  }
  
  public func encode(to encoder: Encoder) throws {
    switch(self){
    case .Points:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("px", forKey: .unit)
    case .Zero:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("px", forKey: .unit)
    case .Percent:
      var container = encoder.container(keyedBy: CodingKeys.self)
      try container.encode(value, forKey: .value)
      try container.encode("%", forKey: .unit)
    case .Auto:
      var container = encoder.singleValueContainer()
      try container.encode("auto")
      break
    }
  }
  
  enum CodingKeys: String, CodingKey {
    case value
    case unit
  }
}


@objc(MasonAlignItems)
public enum AlignItems: Int, RawRepresentable {
  case Normal = -1
  case Start
  case End
  case Center
  case Baseline
  case Stretch
  case FlexStart
  case FlexEnd
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return -1
    case .Start:
      return 0
    case .End:
      return 1
    case .Center:
      return 2
    case .Baseline:
      return 3
    case .Stretch:
      return 4
    case .FlexStart:
      return 5
    case .FlexEnd:
      return 6
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .Normal
    case 0:
      self = .Start
    case 1:
      self = .End
    case 2:
      self = .Center
    case 3:
      self = .Baseline
    case 4:
      self = .Stretch
    case 5:
      self = .FlexStart
    case 6:
      self = .FlexEnd
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Start:
      return "start"
    case .End:
      return "end"
    case .Center:
      return "center"
    case .Baseline:
      return "baseline"
    case .Stretch:
      return "stretch"
    case .FlexStart:
      return "flex-start"
    case .FlexEnd:
      return "flex-end"
    }
  }
}

@objc(MasonAlignSelf)
public enum AlignSelf: Int, RawRepresentable {
  case Normal = -1
  case Start
  case End
  case Center
  case Baseline
  case Stretch
  case FlexStart
  case FlexEnd
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return -1
    case .Start:
      return 0
    case .End:
      return 1
    case .Center:
      return 2
    case .Baseline:
      return 3
    case .Stretch:
      return 4
    case .FlexStart:
      return 5
    case .FlexEnd:
      return 6
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .Normal
    case 0:
      self = .Start
    case 1:
      self = .End
    case 2:
      self = .Center
    case 3:
      self = .Baseline
    case 4:
      self = .Stretch
    case 5:
      self = .FlexStart
    case 6:
      self = .FlexEnd
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Start:
      return "start"
    case .End:
      return "end"
    case .Center:
      return "center"
    case .Baseline:
      return "baseline"
    case .Stretch:
      return "stretch"
    case .FlexStart:
      return "flex-start"
    case .FlexEnd:
      return "flex-end"
    }
  }
}

@objc(MasonAlignContent)
public enum AlignContent: Int, RawRepresentable  {
  case Normal = -1
  case Start
  case End
  case Center
  case Stretch
  case SpaceBetween
  case SpaceAround
  case SpaceEvenly
  case FlexStart
  case FlexEnd
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return -1
    case .Start:
      return 0
    case .End:
      return 1
    case .Center:
      return 2
    case .Stretch:
      return 3
    case .SpaceBetween:
      return 4
    case .SpaceAround:
      return 5
    case .SpaceEvenly:
      return 6
    case .FlexStart:
      return 7
    case .FlexEnd:
      return 8
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .Normal
    case 0:
      self = .Start
    case 1:
      self = .End
    case 2:
      self = .Center
    case 3:
      self = .Stretch
    case 4:
      self = .SpaceBetween
    case 5:
      self = .SpaceAround
    case 6:
      self = .SpaceEvenly
    case 7:
      self = .FlexStart
    case 8:
      self = .FlexEnd
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Start:
      return "start"
    case .End:
      return "end"
    case .Center:
      return "center"
    case .Stretch:
      return "stretch"
    case .SpaceBetween:
      return "space-between"
    case .SpaceAround:
      return "space-around"
    case .SpaceEvenly:
      return "space-evenly"
    case .FlexStart:
      return "flex-start"
    case .FlexEnd:
      return "flex-end"
    }
  }
}

@objc(MasonDirection)
public enum Direction: Int, RawRepresentable {
  case Inherit
  case LTR
  case RTL
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Inherit:
      return 0
    case .LTR:
      return 1
    case .RTL:
      return 2
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Inherit
    case 1:
      self = .LTR
    case 2:
      self = .RTL
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Inherit:
      return "inherit"
    case .LTR:
      return "ltr"
    case .RTL:
      return "rtl"
    }
  }
}

@objc(MasonDisplay)
public enum Display: Int, RawRepresentable, CustomStringConvertible {
  case None
  case Flex
  case Grid
  case Block
  case Inline
  case InlineBlock
  case InlineFlex
  case InlineGrid
  case GridLanes
  case InlineGridLanes
  case Contents

  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return 0
    case .Flex:
      return 1
    case .Grid:
      return 2
    case .Block:
      return 3
    case .Inline:
      return 4
    case .InlineBlock:
      return 5
    case .InlineFlex:
      return 6
    case .InlineGrid:
      return 7
    case .GridLanes:
      return 8
    case .InlineGridLanes:
      return 9
    case .Contents:
      return 11
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .None
    case 1:
      self = .Flex
    case 2:
      self = .Grid
    case 3:
      self = .Block
    case 4:
      self = .Inline
    case 5:
      self = .InlineBlock
    case 6:
      self = .InlineFlex
    case 7:
      self = .InlineGrid
    case 8:
      self = .GridLanes
    case 9:
      self = .InlineGridLanes
    case 11:
      self = .Contents
    default:
      return nil
    }
  }
  
  
  var cssValue: String {
    switch self {
    case .None:
      return "none"
    case .Flex:
      return "flex"
    case .Grid:
      return "grid"
    case .Block:
      return "block"
    case .Inline:
      return "inline"
    case .InlineBlock:
      return "inline-block"
    case .InlineFlex:
      return "inline-flex"
    case .InlineGrid:
      return "inline-grid"
    case .GridLanes:
      return "grid-lanes"
    case .InlineGridLanes:
      return "inline-grid-lanes"
    case .Contents:
      return "contents"
    }
  }
  
  public var description: String {
    return cssValue
  }
}

@objc(MasonFlexDirection)
public enum FlexDirection: Int, RawRepresentable, CustomStringConvertible {
  case Row
  case Column
  case RowReverse
  case ColumnReverse
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Row:
      return 0
    case .Column:
      return 1
    case .RowReverse:
      return 2
    case .ColumnReverse:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Row
    case 1:
      self = .Column
    case 2:
      self = .RowReverse
    case 3:
      self = .ColumnReverse
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Row:
      return "row"
    case .Column:
      return "column"
    case .RowReverse:
      return "row-reverse"
    case .ColumnReverse:
      return "column-reverse"
    }
  }
  public var description: String {
    return cssValue
  }
}



@objc(MasonJustifyItems)
public enum JustifyItems: Int, RawRepresentable {
  case Normal = -1
  case Start
  case End
  case Center
  case Baseline
  case Stretch
  case FlexStart
  case FlexEnd
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return -1
    case .Start:
      return 0
    case .End:
      return 1
    case .Center:
      return 2
    case .Baseline:
      return 3
    case .Stretch:
      return 4
    case .FlexStart:
      return 5
    case .FlexEnd:
      return 6
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .Normal
    case 0:
      self = .Start
    case 1:
      self = .End
    case 2:
      self = .Center
    case 3:
      self = .Baseline
    case 4:
      self = .Stretch
    case 5:
      self = .FlexStart
    case 6:
      self = .FlexEnd
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Start:
      return "start"
    case .End:
      return "end"
    case .Center:
      return "center"
    case .Baseline:
      return "baseline"
    case .Stretch:
      return "stretch"
    case .FlexStart:
      return "flex-start"
    case .FlexEnd:
      return "flex-end"
    }
  }
}

@objc(MasonJustifySelf)
public enum JustifySelf: Int, RawRepresentable {
  case Normal = -1
  case Start
  case End
  case Center
  case Baseline
  case Stretch
  case FlexStart
  case FlexEnd
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return -1
    case .Start:
      return 0
    case .End:
      return 1
    case .Center:
      return 2
    case .Baseline:
      return 3
    case .Stretch:
      return 4
    case .FlexStart:
      return 5
    case .FlexEnd:
      return 6
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .Normal
    case 0:
      self = .Start
    case 1:
      self = .End
    case 2:
      self = .Center
    case 3:
      self = .Baseline
    case 4:
      self = .Stretch
    case 5:
      self = .FlexStart
    case 6:
      self = .FlexEnd
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Start:
      return "start"
    case .End:
      return "end"
    case .Center:
      return "center"
    case .Baseline:
      return "baseline"
    case .Stretch:
      return "stretch"
    case .FlexStart:
      return "flex-start"
    case .FlexEnd:
      return "flex-end"
    }
  }
}

@objc(MasonJustifyContent)
public enum JustifyContent: Int, RawRepresentable {
  case Normal = -1
  case Start
  case End
  case Center
  case Stretch
  case SpaceBetween
  case SpaceAround
  case SpaceEvenly
  case FlexStart
  case FlexEnd
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return -1
    case .Start:
      return 0
    case .End:
      return 1
    case .Center:
      return 2
    case .Stretch:
      return 3
    case .SpaceBetween:
      return 4
    case .SpaceAround:
      return 5
    case .SpaceEvenly:
      return 6
    case .FlexStart:
      return 7
    case .FlexEnd:
      return 8
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .Normal
    case 0:
      self = .Start
    case 1:
      self = .End
    case 2:
      self = .Center
    case 3:
      self = .Stretch
    case 4:
      self = .SpaceBetween
    case 5:
      self = .SpaceAround
    case 6:
      self = .SpaceEvenly
    case 7:
      self = .FlexStart
    case 8:
      self = .FlexEnd
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Start:
      return "start"
    case .End:
      return "end"
    case .Center:
      return "center"
    case .Stretch:
      return "stretch"
    case .SpaceBetween:
      return "space-between"
    case .SpaceAround:
      return "space-around"
    case .SpaceEvenly:
      return "space-evenly"
    case .FlexStart:
      return "flex-start"
    case .FlexEnd:
      return "flex-start"
    }
  }
}

@objc(MasonOverflow)
public enum Overflow: Int, RawRepresentable, Codable {
  case Visible
  case Hidden
  case Scroll
  case Clip
  case Auto
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Visible:
      return 0
    case .Hidden:
      return 1
    case .Scroll:
      return 2
    case .Clip:
      return 3
    case .Auto:
      return 4
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Visible
    case 1:
      self = .Hidden
    case 2:
      self = .Scroll
    case 3:
      self = .Clip
    case 4:
      self = .Auto
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Visible:
      return "visible"
    case .Hidden:
      return "hidden"
    case .Scroll:
      return "scroll"
    case .Clip:
      return "clip"
    case .Auto:
      return "auto"
    }
  }
}

internal enum DisplayMode: Int, RawRepresentable {
  case None
  case Inline
  case Box
  /// A list item node's mode, set by the core; its display is the stored inner one.
  case ListItem
  case Contents
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return 0
    case .Inline:
      return 1
    case .Box:
      return 2
    case .ListItem:
      return 3
    case .Contents:
      return StyleKeys.DISPLAY_MODE_CONTENTS
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .None
    case 1:
      self = .Inline
    case 2:
      self = .Box
    case 3:
      self = .ListItem
    case StyleKeys.DISPLAY_MODE_CONTENTS:
      self = .Contents
    default:
      return nil
    }
  }
  
}


@objc(MasonPosition)
public enum Position: Int, RawRepresentable {
  case Static
  case Relative
  case Absolute
  case Fixed
  case Sticky

  public typealias RawValue = Int8

  public var rawValue: RawValue {
    switch self {
    case .Static:
      return 0
    case .Relative:
      return 1
    case .Absolute:
      return 2
    case .Fixed:
      return 3
    case .Sticky:
      return 4
    }
  }


  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Static
    case 1:
      self = .Relative
    case 2:
      self = .Absolute
    case 3:
      self = .Fixed
    case 4:
      self = .Sticky
    default:
      return nil
    }
  }


  var cssValue: String {
    switch self {
    case .Static:
      return "static"
    case .Relative:
      return "relative"
    case .Absolute:
      return "absolute"
    case .Fixed:
      return "fixed"
    case .Sticky:
      return "sticky"
    }
  }

}

@objc(MasonFlexWrap)
public enum FlexWrap: Int, RawRepresentable {
  case NoWrap
  case Wrap
  case WrapReverse
  case Balance
  case BalanceReverse
  
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .NoWrap:
      return 0
    case .Wrap:
      return 1
    case .WrapReverse:
      return 2
    case .Balance:
      return 3
    case .BalanceReverse:
      return 4
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .NoWrap
    case 1:
      self = .Wrap
    case 2:
      self = .WrapReverse
    case 3:
      self = .Balance
    case 4:
      self = .BalanceReverse
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .NoWrap:
      return "nowrap"
    case .Wrap:
      return "wrap"
    case .WrapReverse:
      return "wrap-reverse"
    case .Balance:
      return "balance"
    case .BalanceReverse:
      return "balance-reverse"
    }
  }
}

@objc(MasonGridLanesDirection)
public enum GridLanesDirection: Int, RawRepresentable, CustomStringConvertible {
  case Normal
  case Row
  case Column

  public typealias RawValue = Int8

  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return 0
    case .Row:
      return 1
    case .Column:
      return 2
    }
  }

  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Normal
    case 1:
      self = .Row
    case 2:
      self = .Column
    default:
      return nil
    }
  }

  public var description: String {
    switch self {
    case .Normal:
      return "normal"
    case .Row:
      return "row"
    case .Column:
      return "column"
    }
  }
}

@objc(MasonGridAutoFlowWrap)
public enum GridAutoFlow: Int, RawRepresentable {
  case Row
  case Column
  case RowDense
  case ColumnDense
  
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Row:
      return 0
    case .Column:
      return 1
    case .RowDense:
      return 2
    case .ColumnDense:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Row
    case 1:
      self = .Column
    case 2:
      self = .RowDense
    case 3:
      self = .ColumnDense
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Row:
      return "row"
    case .Column:
      return "column"
    case .RowDense:
      return "row-dense"
    case .ColumnDense:
      return "column-dense"
    }
  }
}


public enum GridPlacement: Codable {
  case Auto
  case Line(Int16)
  case Span(Int16)
  
  
  
  static func fromValueType(_ value: Int16, _ type: Int8) -> GridPlacement? {
    return fromValueType(value, Int(type))
  }
  
  static func fromValueType(_ value: Int16, _ type: Int) -> GridPlacement? {
    switch(type){
    case 0:
      return Auto
    case 1:
      return Line(value)
    case 2:
      return Span(value)
    default:
      return nil
    }
  }
  
  internal var type: Int32{
    get{
      switch (self) {
      case .Auto: return 0
      case .Line: return 1
      case .Span: return 2
      }
    }
    
  }
  
  internal var placementValue: Int16{
    get{
      switch (self) {
      case .Auto: return 0
      case .Line(let value): return value
      case .Span(let value): return value
      }
    }
    
  }
  
  var cssValue: String {
    switch self {
    case .Auto:
      return "auto"
    case .Line(let line):
      return "\(line)"
    case .Span(let span):
      return "span \(span)"
    }
  }
  
  public var jsonValue: String? {
    do {
      return try String(data: encoder.encode(self), encoding: .utf8)
    }catch {return nil}
  }
  
  
  public init(from decoder: Decoder) throws {
    let container = try decoder.singleValueContainer()
    let value = try container.decode(String.self)
    switch(value){
    case "auto":
      self = .Auto
      break
    default:
      let val = value.split(separator: " ")
      if(value.contains("span")){
        self = .Span(Int16(String(val.last!))!)
      }else {
        self = .Line(Int16(String(val.first!))!)
      }
      break
    }
  }
  
  public func encode(to encoder: Encoder) throws {
    var container = encoder.singleValueContainer()
    try container.encode(cssValue)
  }
}


@objc(MasonGridPlacementCompatType)
public enum GridPlacementCompatType: Int, RawRepresentable {
  case Auto
  case Line
  case Span
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Auto:
      return 0
    case .Line:
      return 1
    case .Span:
      return 2
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Auto
    case 1:
      self = .Line
    case 2:
      self = .Span
    default:
      return nil
    }
  }
}

enum GridTrackRepetitionType {
  case AutoFill
  case AutoFit
  case Count(UInt16)
}

@objcMembers
@objc(MasonGridTrackRepetition)
public class GridTrackRepetition: NSObject {
  let repetition: GridTrackRepetitionType
  
  init(repetition: GridTrackRepetitionType) {
    self.repetition = repetition
  }
  
  
  public var cssValue: String {
    switch (repetition) {
    case .AutoFill  :
      return "auto-fill"
    case .AutoFit:
      return "auto-fit"
    case .Count(let count):
      return "\(count)"
    }
  }
  
  public var type: Int32 {
    switch(repetition){
    case .AutoFill:
      return 0
    case .AutoFit:
      return 1
    case .Count(_):
      return 2
    }
  }
  
  public var value: UInt16 {
    switch(repetition){
    case .Count(let value):
      return value
    default:
      return 0
    }
  }
  
  public static let AutoFill = GridTrackRepetition(repetition: GridTrackRepetitionType.AutoFill)
  
  public static let AutoFit = GridTrackRepetition(repetition: GridTrackRepetitionType.AutoFit)
  
  public static func Count(_ value: UInt16) -> GridTrackRepetition {
    return GridTrackRepetition(repetition: GridTrackRepetitionType.Count(value))
  }
  
}



/// `text-decoration-line` as a bit set shared with TS and Kotlin: 1 underline,
/// 2 overline, 4 line-through. `spelling-error` (8) and `grammar-error` (16) stand alone.
@objc(MasonDecorationLine)
public enum DecorationLine: Int, RawRepresentable {
  case None
  case Underline
  case Overline
  case UnderlineOverline
  case LineThrough
  case UnderlineLineThrough
  case OverlineLineThrough
  case UnderlineOverlineLineThrough
  case SpellingError
  case GrammarError

  public typealias RawValue = Int8

  static let underlineBit: Int8 = 1
  static let overlineBit: Int8 = 2
  static let lineThroughBit: Int8 = 4

  public var rawValue: RawValue {
    switch self {
    case .None: return 0
    case .Underline: return 1
    case .Overline: return 2
    case .UnderlineOverline: return 3
    case .LineThrough: return 4
    case .UnderlineLineThrough: return 5
    case .OverlineLineThrough: return 6
    case .UnderlineOverlineLineThrough: return 7
    case .SpellingError: return 8
    case .GrammarError: return 16
    }
  }

  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0: self = .None
    case 1: self = .Underline
    case 2: self = .Overline
    case 3: self = .UnderlineOverline
    case 4: self = .LineThrough
    case 5: self = .UnderlineLineThrough
    case 6: self = .OverlineLineThrough
    case 7: self = .UnderlineOverlineLineThrough
    case 8: self = .SpellingError
    case 16: self = .GrammarError
    default: return nil
    }
  }

  var hasUnderline: Bool { rawValue < 8 && rawValue & DecorationLine.underlineBit != 0 }
  var hasOverline: Bool { rawValue < 8 && rawValue & DecorationLine.overlineBit != 0 }
  var hasLineThrough: Bool { rawValue < 8 && rawValue & DecorationLine.lineThroughBit != 0 }
  var isSpellingError: Bool { self == .SpellingError }
  var isGrammarError: Bool { self == .GrammarError }


  var cssValue: String {
    switch self {
    case .None: return "none"
    case .SpellingError: return "spelling-error"
    case .GrammarError: return "grammar-error"
    default:
      var parts: [String] = []
      if hasUnderline { parts.append("underline") }
      if hasOverline { parts.append("overline") }
      if hasLineThrough { parts.append("line-through") }
      return parts.joined(separator: " ")
    }
  }
}


@objc(MasonTextTransform)
public enum TextTransform: Int, RawRepresentable {
  case None
  case Capitalize
  case Uppercase
  case Lowercase
  case FullWidth
  case FullSizeKana
  case MathAuto
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return 0
    case .Capitalize:
      return 1
    case .Uppercase:
      return 2
    case .Lowercase:
      return 3
    case .FullWidth:
      return 4
    case .FullSizeKana:
      return 5
    case .MathAuto:
      return 6
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .None
    case 1:
      self = .Capitalize
    case 2:
      self = .Uppercase
    case 3:
      self = .Lowercase
    case 4:
      self = .FullWidth
    case 5:
      self = .FullSizeKana
    case 6:
      self = .MathAuto
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .None:
      return "none"
    case .Capitalize:
      return "capitalize"
    case .Uppercase:
      return "uppercase"
    case .Lowercase:
      return "lowercase"
    case .FullWidth:
      return "full-width"
    case .FullSizeKana:
      return "full-size-kana"
    case .MathAuto:
      return "math-auto"
    }
  }
}


@objc(MasonFontStyle)
public enum FontStyle: Int, RawRepresentable, CustomStringConvertible {
  case Normal
  case Italic
  case Oblique
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return 0
    case .Italic:
      return 1
    case .Oblique:
      return 2
    }
  }
  
  internal init(fontStyle: NSCFontStyle) {
    switch (fontStyle.type)
    {
    case .normal:
      self = .Normal
    case .italic:
      self = .Italic
    case .oblique:
      self = .Oblique
    @unknown default:
      self = .Normal
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Normal
    case 1:
      self = .Italic
    case 2:
      self = .Oblique
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Italic:
      return "italic"
    case .Oblique:
      return "oblique"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


@objc(MasonTextWrap)
public enum TextWrap: Int, RawRepresentable, CustomStringConvertible {
  case Wrap
  case NoWrap
  case Balance
  case Pretty
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Wrap:
      return 0
    case .NoWrap:
      return 1
    case .Balance:
      return 2
    case .Pretty:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Wrap
    case 1:
      self = .NoWrap
    case 2:
      self = .Balance
    case 3:
      self = .Pretty
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .NoWrap:
      return "nowrap"
    case .Wrap:
      return "wrap"
    case .Balance:
      return "balance"
    case .Pretty:
      return "pretty"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


@objc(MasonWhiteSpace)
public enum WhiteSpace: Int, RawRepresentable, CustomStringConvertible {
  case Normal
  case Pre
  case PreWrap
  case PreLine
  case NoWrap
  case BreakSpaces
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return 0
    case .Pre:
      return 1
    case .PreWrap:
      return 2
    case .PreLine:
      return 3
    case .NoWrap:
      return 4
    case .BreakSpaces:
      return 5
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Normal
    case 1:
      self = .Pre
    case 2:
      self = .PreWrap
    case 3:
      self = .PreLine
    case  4:
      self = .NoWrap
    case 5:
      self = .BreakSpaces
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Pre:
      return "pre"
    case .PreWrap:
      return "pre-wrap"
    case .PreLine:
      return "pre-line"
    case .NoWrap:
      return "nowrap"
    case .BreakSpaces:
      return "break-spaces"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


@objc(MasonLineHeight)
public enum LineHeight: Int, RawRepresentable, CustomStringConvertible {
  case Normal
  case Pre
  case PreWrap
  case PreLine
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Normal:
      return 0
    case .Pre:
      return 1
    case .PreWrap:
      return 2
    case .PreLine:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Normal
    case 1:
      self = .Pre
    case 2:
      self = .PreWrap
    case 3:
      self = .PreLine
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Normal:
      return "normal"
    case .Pre:
      return "pre"
    case .PreWrap:
      return "pre-wrap"
    case .PreLine:
      return "pre-line"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


public enum TextOverflow: CustomStringConvertible {
  case Clip
  case Ellipse(String?)
  case Custom(String)
  public typealias RawValue = Int8
  var rawValue: Int32 {
    switch(self){
    case .Clip:
      return 0
    case .Ellipse(let value):
      if(value == nil){
        return 1
      }
      return 2
    case .Custom(_):
      return 3
    }
  }
  
  var cssValue: String {
    switch self {
    case .Clip:
      return "clip"
    case .Ellipse(let value):
      guard let value = value else {
        return "ellipsis"
      }
      return "ellipsis \(value)"
    case .Custom(let value):
      return value
    }
  }
  
  public var description: String {
    return cssValue
  }
}

@objcMembers
@objc(MasonTextOverflowCompat)
public class TextOverflowCompat: NSObject {
  internal var flow: TextOverflow
  init(flow: TextOverflow) {
    self.flow = flow
  }
  public static let Clip = TextOverflowCompat(flow: .Clip)
  
  public static func Ellipse(_ value: String? = nil) -> TextOverflowCompat {
    return TextOverflowCompat(flow: .Ellipse(value))
  }
  
  public static func Custom(_ value: String) -> TextOverflowCompat {
    return TextOverflowCompat(flow: .Custom(value))
  }
  
  
  var cssValue: String {
    switch self.flow {
    case .Clip:
      return "clip"
    case .Ellipse(let value):
      guard let value = value else {
        return "ellipsis"
      }
      return "ellipsis \(value)"
    case .Custom(let value):
      return value
    }
  }
  
  public override var description: String {
    return cssValue
  }
}


@objc(MasonTextJustify)
public enum TextJustify: Int, RawRepresentable, CustomStringConvertible {
  case None
  case Auto
  case InterWord
  case InterCharacter
  case Distribute
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return -1
    case .Auto:
      return 0
    case .InterWord:
      return 1
    case .InterCharacter:
      return 2
    case .Distribute:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case -1:
      self = .None
    case 0:
      self = .Auto
    case 1:
      self = .InterWord
    case 2:
      self = .InterCharacter
    case 3:
      self = .Distribute
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .None:
      return "none"
    case .Auto:
      return "auto"
    case .InterWord:
      return "inter-word"
    case .InterCharacter:
      return "inter-character"
    case .Distribute:
      return "distribute"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


@objc(MasonDecorationStyle)
public enum DecorationStyle: Int, RawRepresentable, CustomStringConvertible  {
  case Solid
  case Double
  case Dotted
  case Dashed
  case Wavy
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Solid:
      return 0
    case .Double:
      return 1
    case .Dotted:
      return 2
    case .Dashed:
      return 3
    case .Wavy:
      return 4
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Solid
    case 1:
      self = .Double
    case 2:
      self = .Dotted
    case 3:
      self = .Dashed
    case 4:
      self = .Wavy
    default:
      return nil
    }
  }
  

  var cssValue: String {
    switch self {
    case .Solid:
      return "solid"
    case .Double:
      return "double"
    case .Dotted:
      return "dotted"
    case .Dashed:
      return "dashed"
    case .Wavy:
      return "wavy"
    }
  }
  
  public var description: String {
    return cssValue
  }
}



@objc(MasonFloat)
public enum MasonFloat: Int, RawRepresentable, CustomStringConvertible {
  case None
  case Left
  case Right
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return 0
    case .Left:
      return 1
    case .Right:
      return 2
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .None
    case 1:
      self = .Left
    case 2:
      self = .Right
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .None:
      return "none"
    case .Left:
      return "left"
    case .Right:
      return "right"
    }
  }
  
  public var description: String {
    return cssValue
  }
}



@objc(MasonClear)
public enum Clear: Int, RawRepresentable, CustomStringConvertible {
  case None
  case Left
  case Right
  case Both
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return 0
    case .Left:
      return 1
    case .Right:
      return 2
    case .Both:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .None
    case 1:
      self = .Left
    case 2:
      self = .Right
    case 3:
      self = .Both
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .None:
      return "none"
    case .Left:
      return "left"
    case .Right:
      return "right"
    case .Both:
      return "both"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


@objc(MasonObjectFit)
public enum ObjectFit: Int, RawRepresentable, CustomStringConvertible {
  case Contain
  case Cover
  case Fill
  case None
  case ScaleDown
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Contain:
      return 0
    case .Cover:
      return 1
    case .Fill:
      return 2
    case .None:
      return 3
    case .ScaleDown:
      return 3
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Contain
    case 1:
      self = .Cover
    case 2:
      self = .Fill
    case 3:
      self = .None
    case 4:
      self = .ScaleDown
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Contain:
      return "contain"
    case .Cover:
      return "cover"
    case .Fill:
      return "fill"
    case .None:
      return "none"
    case .ScaleDown:
      return "scale-down"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


public enum VerticalAlign {
  case Baseline
  case Length
  case Percent
  case Sub
  case Super
  case Top
  case TextTop
  case Middle
  case Bottom
  case TextBottom
  
  public var rawValue: Int32 {
    switch self {
    case .Baseline, .Length, .Percent:
      return 0
    case .Sub:
      return 6
    case .Super:
      return 7
    case .Top:
      return 1
    case .TextTop:
      return 2
    case .Middle:
      return 3
    case .Bottom:
      return 4
    case .TextBottom:
      return 5
    }
  }
}


@objc(MasonVerticalAlignValue)
public class MasonVerticalAlignValue: NSObject {
  let align: VerticalAlign
  let offset: Float
  let isPercent: Bool
  
  public static let Baseline = MasonVerticalAlignValue(align: .Baseline)
  
  public static func length(_ value: Float) -> MasonVerticalAlignValue {
    return MasonVerticalAlignValue(align: .Length, offset: value)
  }
  
  public static func percent(_ value: Float) -> MasonVerticalAlignValue {
    return MasonVerticalAlignValue(align: .Percent, offset: value)
  }
  
  public static let Sub = MasonVerticalAlignValue(align: .Sub)
  
  public static let Super = MasonVerticalAlignValue(align: .Super)
  
  public static let Top = MasonVerticalAlignValue(align: .Top)
  
  public static let TextTop = MasonVerticalAlignValue(align: .TextTop)
  
  public static let Middle = MasonVerticalAlignValue(align: .Middle)
  
  public static let Bottom = MasonVerticalAlignValue(align: .Bottom)
  
  public static let TextBottom = MasonVerticalAlignValue(align: .TextBottom)
  
  
  init(align vAlign: VerticalAlign, isPercent percentage: Bool = false, offset value: Float = 0) {
    align = vAlign
    isPercent = percentage
    offset = value
  }
  
  public init(style: MasonStyle) {
    isPercent = style.getUInt8(StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET) == 1
    offset = style.getFloat(StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET)
    
    if(isPercent){
      align = VerticalAlign.Percent
    }else if (offset > 0){
      align = VerticalAlign.Length
    }else {
      switch style.getUInt8(StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET) {
      case 0:
        align = .Baseline
      case 1:
        align = .Sub
      case 2:
        align = .Super
      case 3:
        align = .Top
      case 4:
        align = .TextTop
      case 5:
        align = .Middle
      case 6:
        align = .Bottom
      case 7:
        align = .TextBottom
      default:
        // todo invalid
        align = VerticalAlign.Baseline
      }
    }
    
    super.init()
  }
  
}


/// CSS `appearance`.
@objc(MasonInputAppearance)
public enum MasonInputAppearance: Int8, RawRepresentable, CustomStringConvertible {
  public typealias RawValue = Int8
  case Auto
  case None
  public var description: String {
    switch(self){
    case .Auto:
      return "auto"
    case .None:
      return "none"
    }
  }

  public init?(rawValue: Int8) {
    switch(rawValue){
    case 0:
      self = .Auto
    case 1:
      self = .None
    default:
      return nil
    }
  }

  public var rawValue: Int8 {
    switch(self){
    case .Auto:
      0
    case .None:
      1
    }
  }

  /// Only `none` turns the native control off; `menulist-button`, `textfield` and every
  /// other keyword render the control as `auto` does.
  public init(css: String) {
    self = css.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == "none" ? .None : .Auto
  }
}

@objc(MasonInputType)
public enum MasonInputType: Int8, RawRepresentable, CustomStringConvertible {
  public typealias RawValue = Int8
  case Text
  case Button
  case Checkbox
  case Email
  case Password
  case Date
  case Radio
  case Number
  case Range
  case Tel
  case Url
  case Color
  case File
  case Submit
  case Search
  case Time
  case DatetimeLocal
  case Month
  case Week
  case Reset
  case Hidden
  case Select
  public var description: String {
    switch(self){case .Text:
      return "text"
    case .Button:
      return "button"
    case .Checkbox:
      return "checkbox"
    case .Email:
      return "email"
    case .Password:
      return "password"
    case .Date:
      return "date"
    case .Radio:
      return "radio"
    case .Number:
      return "number"
    case .Range:
      return "range"
    case .Tel:
      return "tel"
    case .Url:
      return "url"
    case .Color:
      return "color"
    case .File:
      return "file"
    case .Submit:
      return "submit"
    case .Search:
      return "search"
    case .Time:
      return "time"
    case .DatetimeLocal:
      return "datetime-local"
    case .Month:
      return "month"
    case .Week:
      return "week"
    case .Reset:
      return "reset"
    case .Hidden:
      return "hidden"
    case .Select:
      return "select"
    }
  }
  
  public init?(rawValue: Int8) {
    switch(rawValue){
    case 0:
      self = .Text
    case 1:
      self = .Button
    case 2:
      self = .Checkbox
    case 3:
      self = .Email
    case 4:
      self = .Password
    case 5:
      self = .Date
    case 6:
      self = .Radio
    case 7:
      self = .Number
    case 8:
      self = .Range
    case 9:
      self = .Tel
    case 10:
      self = .Url
    case 11:
      self = .Color
    case 12:
      self = .File
    case 13:
      self = .Submit
    case 14:
      self = .Search
    case 15:
      self = .Time
    case 16:
      self = .DatetimeLocal
    case 17:
      self = .Month
    case 18:
      self = .Week
    case 19:
      self = .Reset
    case 20:
      self = .Hidden
    case 21:
      self = .Select
    default:
      return nil
    }
  }
  
  public var rawValue: Int8 {
    switch(self){case .Text:
      0
    case .Button:
      1
    case .Checkbox:
      2
    case .Email:
      3
    case .Password:
      4
    case .Date:
      5
    case .Radio:
      6
    case .Number:
      7
    case .Range:
      8
    case .Tel:
      9
    case .Url:
      10
    case .Color:
      11
    case .File:
      12
    case .Submit:
      13
    case .Search:
      14
    case .Time:
      15
    case .DatetimeLocal:
      16
    case .Month:
      17
    case .Week:
      18
    case .Reset:
      19
    case .Hidden:
      20
    case .Select:
      21
    }
  }
}


@objc(MasonListStylePosition)
public enum ListStylePosition: Int, RawRepresentable, CustomStringConvertible {
  case Outside
  case Inside
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .Outside:
      return 0
    case .Inside:
      return 1
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .Outside
    case 1:
      self = .Inside
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .Outside:
      return "outside"
    case .Inside:
      return "inside"
    }
  }
  
  public var description: String {
    return cssValue
  }
}


@objc(MasonListStyleType)
public enum ListStyleType: Int, RawRepresentable, CustomStringConvertible {
  case None
  case Custom
  case Disc
  case Circle
  case Square
  case Decimal
  case DecimalLeadingZero
  case LowerAlpha
  case UpperAlpha
  case LowerRoman
  case UpperRoman
  case LowerGreek
  
  public typealias RawValue = Int8
  
  public var rawValue: RawValue {
    switch self {
    case .None:
      return 0
    case .Custom:
      return 1
    case .Disc:
      return 2
    case .Circle:
      return 3
    case .Square:
      return 4
    case .Decimal:
      return 5
    case .DecimalLeadingZero:
      return 6
    case .LowerAlpha:
      return 7
    case .UpperAlpha:
      return 8
    case .LowerRoman:
      return 9
    case .UpperRoman:
      return 10
    case .LowerGreek:
      return 11
    }
  }
  
  
  public init?(rawValue: RawValue) {
    switch rawValue {
    case 0:
      self = .None
    case 1:
      self = .Custom
    case 2:
      self = .Disc
    case 3:
      self = .Circle
    case 4:
      self = .Square
    case 5:
      self = .Decimal
    case 6:
      self = .DecimalLeadingZero
    case 7:
      self = .LowerAlpha
    case 8:
      self = .UpperAlpha
    case 9:
      self = .LowerRoman
    case 10:
      self = .UpperRoman
    case 11:
      self = .LowerGreek
    default:
      return nil
    }
  }
  
  var cssValue: String {
    switch self {
    case .None:
      return "none"
    case .Custom:
      return "custom"
    case .Disc:
      return "disc"
    case .Circle:
      return "circle"
    case .Square:
      return "square"
    case .Decimal:
      return "decimal"
    case .DecimalLeadingZero:
      return "decimal-leading-zero"
    case .LowerAlpha:
      return "lower-alpha"
    case .UpperAlpha:
      return "upper-alpha"
    case .LowerRoman:
      return "lower-roman"
    case .UpperRoman:
      return "upper-roman"
    case .LowerGreek:
      return "lower-greek"
    }
  }

  public var description: String {
    return cssValue
  }

  /// The text of item `index`'s numbered marker, or "" for a type drawn as a shape.
  func markerText(_ index: Int) -> String {
    if self == .Decimal { return "\(index)." }
    guard rawValue > ListStyleType.Decimal.rawValue,
          let text = mason_list_marker_text(UInt8(rawValue), Int32(index)) else { return "" }
    defer { mason_util_destroy_string(text) }
    return String(cString: text)
  }
}

// MARK: - FontVariantNumeric

public struct FontVariantNumeric: OptionSet, CustomStringConvertible {
  public let rawValue: UInt8

  public init(rawValue: UInt8) {
    self.rawValue = rawValue
  }

  public static let liningNums        = FontVariantNumeric(rawValue: 1 << 0)
  public static let oldstyleNums      = FontVariantNumeric(rawValue: 1 << 1)
  public static let proportionalNums  = FontVariantNumeric(rawValue: 1 << 2)
  public static let tabularNums       = FontVariantNumeric(rawValue: 1 << 3)
  public static let diagonalFractions = FontVariantNumeric(rawValue: 1 << 4)
  public static let stackedFractions  = FontVariantNumeric(rawValue: 1 << 5)
  public static let ordinal           = FontVariantNumeric(rawValue: 1 << 6)
  public static let slashedZero       = FontVariantNumeric(rawValue: 1 << 7)

  public static let normal = FontVariantNumeric([])

  /// AAT feature type/selector pairs for CoreText
  public var fontFeatureSettings: [(Int, Int)] {
    var features: [(Int, Int)] = []
    // kNumberCaseType (21): 0=lower(oldstyle), 1=upper(lining)
    if contains(.liningNums)   { features.append((21, 1)) }
    if contains(.oldstyleNums) { features.append((21, 0)) }
    // kNumberSpacingType (6): 0=monospaced(tabular), 1=proportional
    if contains(.tabularNums)       { features.append((6, 0)) }
    if contains(.proportionalNums)  { features.append((6, 1)) }
    // kFractionsType (11): 0=noFractions, 1=verticalFractions(stacked), 2=diagonalFractions
    if contains(.diagonalFractions) { features.append((11, 2)) }
    if contains(.stackedFractions)  { features.append((11, 1)) }
    // kVerticalPositionType (10): 0=normal, 1=superiors, 2=inferiors, 3=ordinals
    if contains(.ordinal)      { features.append((10, 3)) }
    // kTypographicExtrasType (14): 0=default, 4=slashedZero
    if contains(.slashedZero)  { features.append((14, 4)) }
    return features
  }

  /// CSS string representation
  public var cssValue: String {
    if rawValue == 0 { return "normal" }
    var parts: [String] = []
    if contains(.liningNums)        { parts.append("lining-nums") }
    if contains(.oldstyleNums)      { parts.append("oldstyle-nums") }
    if contains(.proportionalNums)  { parts.append("proportional-nums") }
    if contains(.tabularNums)       { parts.append("tabular-nums") }
    if contains(.diagonalFractions) { parts.append("diagonal-fractions") }
    if contains(.stackedFractions)  { parts.append("stacked-fractions") }
    if contains(.ordinal)           { parts.append("ordinal") }
    if contains(.slashedZero)       { parts.append("slashed-zero") }
    return parts.joined(separator: " ")
  }

  public var description: String { cssValue }
}
